//! Installs packs from a small HTTP server on localhost.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use packs::{Catalogue, Error, Pack};
use sha2::{Digest, Sha256};

struct Server {
    url: String,
    /// Where each request asked to start.
    ranges: Arc<Mutex<Vec<usize>>>,
}

/// Serves `files` by path, honouring `Range: bytes=N-`. If `cut` is set, the first
/// response stops after that many bytes of its body.
fn serve(files: Vec<(&'static str, Vec<u8>)>, mut cut: Option<usize>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let ranges = Arc::new(Mutex::new(Vec::new()));
    let log = ranges.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            while reader.read_line(&mut request).unwrap() > 2 {}
            let request = request.to_lowercase();
            let path = request.split_whitespace().nth(1).unwrap();
            let from = request
                .lines()
                .find_map(|l| l.strip_prefix("range: bytes="))
                .map_or(0, |r| r.trim_end_matches('-').parse().unwrap());
            log.lock().unwrap().push(from);
            let (_, file) = files.iter().find(|(p, _)| *p == path).unwrap();
            let body = &file[from..];
            write!(
                stream,
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\nConnection: close\r\n\r\n",
                body.len(),
                file.len() - 1,
                file.len()
            )
            .unwrap();
            let _ = stream.write_all(&body[..cut.take().unwrap_or(body.len())]);
        }
    });
    Server { url, ranges }
}

fn sha256(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A tar.bz2 with a plain member, a zstd-compressed one and one the pack does not keep.
fn archive() -> Vec<u8> {
    let mut tar = tar::Builder::new(bzip2::write::BzEncoder::new(
        Vec::new(),
        bzip2::Compression::fast(),
    ));
    let zst = ruzstd::encoding::compress_to_vec(
        &b"dictionary"[..],
        ruzstd::encoding::CompressionLevel::Fastest,
    );
    for (path, data) in [
        ("model/model.bin", &b"model weights"[..]),
        ("model/dict.bin.zst", &zst),
        ("model/README", b"not kept"),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, path, data).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn plain() -> Vec<u8> {
    (0..200_000u32).flat_map(|i| i.to_le_bytes()).collect()
}

fn pack(server: &Server, plain_sha256: &str) -> Pack {
    let archive = archive();
    let json = serde_json::json!({
        "id": "xx-en",
        "lang": "xx",
        "target": "en",
        "name": "Test",
        "version": "1",
        "files": [
            {
                "purpose": "Model",
                "url": format!("{}/model.tar.bz2", server.url),
                "size": archive.len(),
                "sha256": sha256(&archive),
                "licence": "MIT",
                "attribution": "Test",
                "extract": [
                    {"from": "model/model.bin", "to": "speech/model.bin", "size": 13},
                    {"from": "model/dict.bin.zst", "to": "dict.bin", "size": 10}
                ]
            },
            {
                "purpose": "Weights",
                "url": format!("{}/plain.bin", server.url),
                "size": plain().len(),
                "sha256": plain_sha256,
                "licence": "MIT",
                "attribution": "Test",
                "path": "plain.bin"
            }
        ],
        "manifest": {"model": {"path": "speech/model.bin", "threads": 4}, "dictionary": "dict.bin", "other": "plain"}
    });
    serde_json::from_value(json).unwrap()
}

fn files() -> Vec<(&'static str, Vec<u8>)> {
    vec![("/model.tar.bz2", archive()), ("/plain.bin", plain())]
}

fn install(pack: &Pack, dir: &Path) -> Result<(), Error> {
    packs::install(pack, dir, |_| {}, &AtomicBool::new(false))
}

fn assert_nothing_installed(dir: &Path) {
    assert!(packs::installed(dir).unwrap().is_empty());
    assert!(!dir.join("xx-en").exists());
}

#[test]
fn bundled_catalogue() {
    let catalogue = Catalogue::bundled();
    assert!(!catalogue.packs.is_empty());
    for pack in &catalogue.packs {
        for file in &pack.files {
            assert_eq!(file.sha256.len(), 64, "{}", file.url);
            assert!(!file.licence.is_empty() && !file.attribution.is_empty());
        }
    }
}

#[test]
fn resumes_an_interrupted_download_then_loads_and_removes() {
    let server = serve(files(), None);
    let pack = pack(&server, &sha256(&plain()));
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let cut = serve(files(), Some(300_000));
    let cut_pack = {
        let mut p = pack.clone();
        p.files[1].url = format!("{}/plain.bin", cut.url);
        p
    };

    assert!(install(&cut_pack, dir).is_err());
    assert_nothing_installed(dir);
    install(&cut_pack, dir).unwrap();
    assert_eq!(*cut.ranges.lock().unwrap(), [0, 300_000]);

    let installed = packs::installed(dir).unwrap();
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].version, "1");
    let root = dir.join("xx-en");
    assert_eq!(
        std::fs::read(root.join("speech/model.bin")).unwrap(),
        b"model weights"
    );
    assert_eq!(std::fs::read(root.join("dict.bin")).unwrap(), b"dictionary");
    assert_eq!(std::fs::read(root.join("plain.bin")).unwrap(), plain());
    assert!(!root.join("README").exists());
    assert!(!dir.join(".partial/xx-en").exists());

    let manifest = packs::load("xx-en", dir).unwrap();
    let path = |p: &str| root.join(p).to_string_lossy().into_owned();
    assert_eq!(
        manifest,
        serde_json::json!({"model": {"path": path("speech/model.bin"), "threads": 4}, "dictionary": path("dict.bin"), "other": "plain"})
    );

    // Installing again replaces the pack.
    install(&pack, dir).unwrap();
    assert_eq!(packs::installed(dir).unwrap().len(), 1);

    packs::remove("xx-en", dir).unwrap();
    assert_nothing_installed(dir);
    assert!(matches!(
        packs::load("xx-en", dir),
        Err(Error::NotInstalled(_))
    ));
}

#[test]
fn rejects_a_wrong_checksum() {
    let server = serve(files(), None);
    let pack = pack(&server, &sha256(b"something else"));
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        install(&pack, dir.path()),
        Err(Error::Checksum(_))
    ));
    assert_nothing_installed(dir.path());
    let partial = dir
        .path()
        .join(".partial/xx-en")
        .join(&pack.files[1].sha256);
    assert!(!partial.exists());
}

#[test]
fn cancels_and_resumes() {
    let server = serve(files(), None);
    let pack = pack(&server, &sha256(&plain()));
    let dir = tempfile::tempdir().unwrap();
    let cancel = AtomicBool::new(false);
    let result = packs::install(
        &pack,
        dir.path(),
        |p| {
            if p.file == 1 && p.done > 100_000 {
                cancel.store(true, Ordering::Relaxed);
            }
        },
        &cancel,
    );
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_nothing_installed(dir.path());

    let mut last = None;
    packs::install(
        &pack,
        dir.path(),
        |p| last = Some(p),
        &AtomicBool::new(false),
    )
    .unwrap();
    let last = last.unwrap();
    assert_eq!(last.all_done, last.all_total);
    let ranges = server.ranges.lock().unwrap();
    assert_eq!(ranges.len(), 3, "{ranges:?}");
    assert!(ranges[2] > 100_000, "{ranges:?}");
}

#[test]
fn checks_free_space_first() {
    let server = serve(files(), None);
    let mut pack = pack(&server, &sha256(&plain()));
    pack.files[1].size = 1 << 60;
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        install(&pack, dir.path()),
        Err(Error::Space { .. })
    ));
    assert!(server.ranges.lock().unwrap().is_empty());
}

#[test]
fn one_install_or_removal_at_a_time() {
    let server = serve(files(), None);
    let pack = pack(&server, &sha256(&plain()));
    let dir = tempfile::tempdir().unwrap();
    let mut busy = None;
    packs::install(
        &pack,
        dir.path(),
        |_| {
            busy.get_or_insert_with(|| packs::remove("xx-en", dir.path()));
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(matches!(busy, Some(Err(Error::Busy(_)))));
    packs::remove("xx-en", dir.path()).unwrap();
}
