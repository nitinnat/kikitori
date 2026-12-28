//! Lists, installs and removes the packs in the bundled catalogue.
//!
//!     cargo run -p packs --example pack -- list [dir]
//!     cargo run -p packs --example pack -- install <id> <dir>
//!     cargo run -p packs --example pack -- remove <id> <dir>
//!     cargo run -p packs --example pack -- manifest <id> <dir>
//!
//! `manifest` prints the installed pack's manifest with absolute paths. An interrupted
//! install resumes when run again.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use packs::{Catalogue, Stage};

const MB: f64 = 1e6;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let catalogue = Catalogue::bundled();
    let usage =
        "usage: pack list [dir] | install <id> <dir> | remove <id> <dir> | manifest <id> <dir>";
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["list"] | ["list", _] => {
            let installed = match args.get(1) {
                Some(dir) => packs::installed(Path::new(dir))?,
                None => Vec::new(),
            };
            for pack in &catalogue.packs {
                let version = installed
                    .iter()
                    .find(|p| p.id == pack.id)
                    .map(|p| &p.version);
                println!(
                    "{}  {} ({} to {}) v{}, {:.0} MB to download, {:.0} MB installed{}",
                    pack.id,
                    pack.name,
                    pack.lang,
                    pack.target,
                    pack.version,
                    pack.download_size() as f64 / MB,
                    pack.installed_size() as f64 / MB,
                    version.map_or(String::new(), |v| format!(", v{v} is installed")),
                );
            }
        }
        ["install", id, dir] => {
            let pack = catalogue.get(id).ok_or(format!("no pack {id}"))?;
            let start = Instant::now();
            let mut shown = (usize::MAX, Stage::Download, u64::MAX);
            packs::install(
                pack,
                Path::new(dir),
                |p| {
                    let percent = p.all_done * 100 / p.all_total;
                    if shown != (p.file, p.stage, percent) {
                        shown = (p.file, p.stage, percent);
                        let verb = match p.stage {
                            Stage::Download => "downloading",
                            Stage::Unpack => "unpacking",
                        };
                        eprintln!(
                            "{percent:3}%  {verb} {} {:.0}/{:.0} MB  ({:.0} s)",
                            pack.files[p.file].purpose.to_lowercase(),
                            p.done as f64 / MB,
                            p.total as f64 / MB,
                            start.elapsed().as_secs_f64()
                        );
                    }
                },
                &AtomicBool::new(false),
            )?;
            println!("installed {id} in {:.0} s", start.elapsed().as_secs_f64());
        }
        ["remove", id, dir] => packs::remove(id, Path::new(dir))?,
        ["manifest", id, dir] => {
            let manifest = packs::load(id, Path::new(dir))?;
            println!("{}", serde_json::to_string_pretty(&manifest)?);
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}
