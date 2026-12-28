//! Language packs: the catalogue of packs the app can download, and installing, removing
//! and loading them. A pack is entirely described by its catalogue entry; nothing here
//! knows any language.
//!
//! In the directory packs are installed in:
//!
//! - `<id>/` is an installed pack. Its catalogue entry is written to `<id>/pack.json`
//!   before the directory gets its name, so a pack is either all there or not there.
//! - `.partial/<id>/` holds downloads, named by checksum so an interrupted one resumes,
//!   and the pack while it is being assembled.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ruzstd::decoding::StreamingDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

const PARTIAL: &str = ".partial";
const ENTRY: &str = "pack.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Catalogue {
    pub packs: Vec<Pack>,
}

impl Catalogue {
    /// The catalogue shipped with the app, `packs/catalogue.json`.
    pub fn bundled() -> Self {
        Self::parse(include_str!("../../../packs/catalogue.json")).expect("bundled catalogue")
    }

    pub fn parse(json: &str) -> Result<Self, Error> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn get(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|p| p.id == id)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Pack {
    /// Names the pack's directory.
    pub id: String,
    /// BCP 47 tag of the spoken language.
    pub lang: String,
    /// BCP 47 tag of the language lines are translated into.
    pub target: String,
    /// Name to show the user.
    pub name: String,
    pub version: String,
    pub files: Vec<File>,
    /// What the app loads. A string equal to a path the pack installs names that file,
    /// relative to the pack's directory; `load` makes it absolute.
    pub manifest: Value,
}

impl Pack {
    pub fn download_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    pub fn installed_size(&self) -> u64 {
        self.files.iter().map(File::installed_size).sum()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct File {
    /// What the file is for, to show the user.
    pub purpose: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// SPDX identifier.
    pub licence: String,
    /// Credit the app must show the user.
    pub attribution: String,
    #[serde(flatten)]
    pub install: Install,
}

impl File {
    pub fn installed_size(&self) -> u64 {
        match &self.install {
            Install::Path(_) => self.size,
            Install::Extract(members) => members.iter().map(|m| m.size).sum(),
        }
    }

    fn paths(&self) -> Vec<&str> {
        match &self.install {
            Install::Path(path) => vec![path.as_str()],
            Install::Extract(members) => members.iter().map(|m| m.to.as_str()).collect(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Install {
    /// Kept as it is, at this path in the pack's directory.
    Path(String),
    /// A tar archive, compressed as the URL's `.tar.bz2`, `.tar.xz` or `.tar.zst` says, of
    /// which only these members are kept.
    Extract(Vec<Member>),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Member {
    /// Path in the archive. A `.zst` member is decompressed unless `to` ends in `.zst` too.
    pub from: String,
    /// Path in the pack's directory.
    pub to: String,
    /// Size on disk.
    pub size: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Progress {
    /// Index into the pack's `files`.
    pub file: usize,
    pub stage: Stage,
    /// Bytes of the file downloaded, or read while unpacking it.
    pub done: u64,
    pub total: u64,
    /// The same over the whole install, in which every file is downloaded and then every
    /// archive is read once more to unpack it.
    pub all_done: u64,
    pub all_total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Download,
    Unpack,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The server could not be reached or stopped answering.
    #[error(transparent)]
    Http(#[from] ureq::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("pack {0} is not installed")]
    NotInstalled(String),
    #[error("not enough disk space: {needed} bytes needed, {available} free")]
    Space { needed: u64, available: u64 },
    #[error("{0} does not match its checksum")]
    Checksum(String),
    #[error("{name} is {actual} bytes, expected {expected}")]
    Size {
        name: String,
        expected: u64,
        actual: u64,
    },
    #[error("{0} is not a .tar.bz2, .tar.xz or .tar.zst archive")]
    Format(String),
    #[error("{archive} has no {member}")]
    Missing { archive: String, member: String },
    #[error("pack {0} is being installed or removed by someone else")]
    Busy(String),
    #[error("cancelled")]
    Cancelled,
}

/// The packs installed in `dir`, as their catalogue entries were when installed.
pub fn installed(dir: &Path) -> Result<Vec<Pack>, Error> {
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut packs = Vec::new();
    for entry in entries {
        match fs::read(entry?.path().join(ENTRY)) {
            Ok(json) => packs.push(serde_json::from_slice(&json)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(packs)
}

/// Downloads, checks and unpacks `pack` into `dir`, replacing any installed version.
/// Run again after an error or cancellation, it resumes the downloads where they stopped.
/// `cancel` is checked between reads.
pub fn install(
    pack: &Pack,
    dir: &Path,
    mut progress: impl FnMut(Progress),
    cancel: &AtomicBool,
) -> Result<(), Error> {
    let mut tracker = Tracker {
        report: &mut progress,
        cancel,
        at: Progress {
            file: 0,
            stage: Stage::Download,
            done: 0,
            total: 0,
            all_done: 0,
            all_total: pack.download_size() + archives(pack).map(|f| f.size).sum::<u64>(),
        },
    };
    assemble(pack, dir, &mut tracker).map_err(|e| match e {
        _ if cancel.load(Ordering::Relaxed) => Error::Cancelled,
        // A download that fails midway does so while reading, with an `io::Error`.
        Error::Io(e) if e.get_ref().is_some_and(|e| e.is::<ureq::Error>()) => Error::Http(e.into()),
        e => e,
    })
}

/// Bytes of `pack` already downloaded to `dir` by an install that did not finish.
pub fn downloaded(pack: &Pack, dir: &Path) -> u64 {
    let work = dir.join(PARTIAL).join(&pack.id);
    pack.files
        .iter()
        .map(|f| fs::metadata(work.join(&f.sha256)).map_or(0, |m| m.len().min(f.size)))
        .sum()
}

fn assemble(pack: &Pack, dir: &Path, tracker: &mut Tracker) -> Result<(), Error> {
    let _lock = lock(dir, &pack.id)?;
    let work = dir.join(PARTIAL).join(&pack.id);
    fs::create_dir_all(&work)?;
    let download = |file: &File| work.join(&file.sha256);

    let needed = pack.download_size() - downloaded(pack, dir)
        + archives(pack).map(File::installed_size).sum::<u64>();
    let available = fs4::available_space(&work)?;
    if needed > available {
        return Err(Error::Space { needed, available });
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        // The system's trust store holds the CAs of networks that inspect TLS.
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    for (i, file) in pack.files.iter().enumerate() {
        tracker.start(i, Stage::Download, file.size);
        fetch(&agent, file, &download(file), tracker)?;
    }

    let staging = work.join("pack");
    let old = work.join("old");
    clear(&staging)?;
    clear(&old)?;
    for (i, file) in pack.files.iter().enumerate() {
        if let Install::Extract(members) = &file.install {
            tracker.start(i, Stage::Unpack, file.size);
            unpack(&file.url, members, &download(file), &staging, tracker)?;
            tracker.finish();
        }
    }
    // Moved only once every archive has unpacked, so a failure never costs a download.
    for file in &pack.files {
        if let Install::Path(path) = &file.install {
            let to = staging.join(path);
            fs::create_dir_all(to.parent().unwrap())?;
            fs::rename(download(file), to)?;
        }
    }
    fs::write(staging.join(ENTRY), serde_json::to_vec_pretty(pack)?)?;

    let target = dir.join(&pack.id);
    if target.exists() {
        fs::rename(&target, &old)?;
    }
    fs::rename(&staging, &target)?;
    fs::remove_dir_all(&work)?;
    Ok(())
}

/// Removes the pack `id` from `dir`, with any partial download of it.
pub fn remove(id: &str, dir: &Path) -> Result<(), Error> {
    let _lock = lock(dir, id)?;
    let work = dir.join(PARTIAL).join(id);
    let old = work.join("old");
    fs::create_dir_all(&work)?;
    clear(&old)?;
    match fs::rename(dir.join(id), &old) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    fs::remove_dir_all(&work)?;
    Ok(())
}

/// The manifest of the pack `id` installed in `dir`, with its files' paths made absolute.
pub fn load(id: &str, dir: &Path) -> Result<Value, Error> {
    let root = dir.join(id);
    let json = match fs::read(root.join(ENTRY)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(Error::NotInstalled(id.to_string()));
        }
        json => json?,
    };
    let mut pack: Pack = serde_json::from_slice(&json)?;
    let mut manifest = pack.manifest.take();
    let paths = pack.files.iter().flat_map(File::paths).collect();
    resolve(&mut manifest, &paths, &root);
    Ok(manifest)
}

fn resolve(value: &mut Value, paths: &HashSet<&str>, root: &Path) {
    match value {
        Value::String(s) if paths.contains(s.as_str()) => {
            *s = root.join(&*s).to_string_lossy().into_owned();
        }
        Value::Array(values) => values.iter_mut().for_each(|v| resolve(v, paths, root)),
        Value::Object(map) => map.values_mut().for_each(|v| resolve(v, paths, root)),
        _ => {}
    }
}

fn archives(pack: &Pack) -> impl Iterator<Item = &File> {
    pack.files
        .iter()
        .filter(|f| matches!(f.install, Install::Extract(_)))
}

/// Held while a pack is installed or removed, so that two of these never overlap.
fn lock(dir: &Path, id: &str) -> Result<fs::File, Error> {
    let partial = dir.join(PARTIAL);
    fs::create_dir_all(&partial)?;
    let file = fs::File::create(partial.join(format!("{id}.lock")))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(Error::Busy(id.to_string())),
        Err(fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

fn clear(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Downloads `file` to `path`, continuing from what `path` already holds.
fn fetch(
    agent: &ureq::Agent,
    file: &File,
    path: &Path,
    tracker: &mut Tracker,
) -> Result<(), Error> {
    let mut out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let mut have = out.metadata()?.len();
    if have > file.size {
        out.set_len(0)?;
        have = 0;
    }
    let mut hasher = Sha256::new();
    copy(
        &mut fs::File::open(path)?,
        &mut io::sink(),
        &mut hasher,
        tracker,
    )?;

    if have < file.size {
        let response = agent
            .get(&file.url)
            .header("Range", format!("bytes={have}-"))
            .call()?;
        if response.status() != 206 {
            out.set_len(0)?;
            hasher = Sha256::new();
            tracker.at.done -= have;
            tracker.at.all_done -= have;
            have = 0;
        }
        let mut body = Network(response.into_body().into_reader().take(file.size - have));
        copy(&mut body, &mut out, &mut hasher, tracker)?;
    }

    let actual = out.metadata()?.len();
    if actual != file.size {
        return Err(Error::Size {
            name: file.url.clone(),
            expected: file.size,
            actual,
        });
    }
    let sha256: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if sha256 != file.sha256 {
        fs::remove_file(path)?;
        return Err(Error::Checksum(file.url.clone()));
    }
    Ok(())
}

fn copy(
    from: &mut impl Read,
    to: &mut impl Write,
    hasher: &mut Sha256,
    tracker: &mut Tracker,
) -> io::Result<()> {
    let mut buf = vec![0; 1 << 16];
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        hasher.update(&buf[..n]);
        to.write_all(&buf[..n])?;
        tracker.advance(n)?;
    }
}

fn unpack(
    url: &str,
    members: &[Member],
    archive: &Path,
    to: &Path,
    tracker: &mut Tracker,
) -> Result<(), Error> {
    let input = io::BufReader::new(Tracked {
        inner: fs::File::open(archive)?,
        tracker,
    });
    let tar: Box<dyn Read + '_> = match url.rsplit_once(".tar.") {
        Some((_, "bz2")) => Box::new(bzip2::read::MultiBzDecoder::new(input)),
        Some((_, "xz")) => Box::new(lzma_rust2::XzReader::new(input, true)),
        Some((_, "zst")) => Box::new(StreamingDecoder::new(input).map_err(io::Error::other)?),
        _ => return Err(Error::Format(url.to_string())),
    };
    let mut left: Vec<&Member> = members.iter().collect();
    for entry in tar::Archive::new(tar).entries()? {
        let mut entry = entry?;
        let Some(i) = left
            .iter()
            .position(|m| *entry.path_bytes() == *m.from.as_bytes())
        else {
            continue;
        };
        let member = left.swap_remove(i);
        let path = to.join(&member.to);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut out = fs::File::create(&path)?;
        let size = if member.from.ends_with(".zst") && !member.to.ends_with(".zst") {
            let mut decoder = StreamingDecoder::new(&mut entry).map_err(io::Error::other)?;
            io::copy(&mut decoder, &mut out)?
        } else {
            io::copy(&mut entry, &mut out)?
        };
        if size != member.size {
            return Err(Error::Size {
                name: member.from.clone(),
                expected: member.size,
                actual: size,
            });
        }
    }
    match left.first() {
        Some(member) => Err(Error::Missing {
            archive: url.to_string(),
            member: member.from.clone(),
        }),
        None => Ok(()),
    }
}

struct Tracker<'a> {
    report: &'a mut dyn FnMut(Progress),
    cancel: &'a AtomicBool,
    at: Progress,
}

impl Tracker<'_> {
    fn start(&mut self, file: usize, stage: Stage, total: u64) {
        self.at = Progress {
            file,
            stage,
            done: 0,
            total,
            ..self.at
        };
        (self.report)(self.at);
    }

    fn advance(&mut self, n: usize) -> io::Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        self.at.done += n as u64;
        self.at.all_done += n as u64;
        (self.report)(self.at);
        Ok(())
    }

    /// An archive's end may go unread once its last member is out.
    fn finish(&mut self) {
        self.at.all_done += self.at.total - self.at.done;
        self.at.done = self.at.total;
        (self.report)(self.at);
    }
}

/// Marks its read errors as the network's, so that `install` can tell them from the disk's.
struct Network<R>(R);

impl<R: Read> Read for Network<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0
            .read(buf)
            .map_err(|e| io::Error::other(ureq::Error::Io(e)))
    }
}

/// Counts what is read through it, for unpacking.
struct Tracked<'a, 'b> {
    inner: fs::File,
    tracker: &'a mut Tracker<'b>,
}

impl Read for Tracked<'_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.tracker.advance(n)?;
        Ok(n)
    }
}
