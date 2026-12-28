//! The Languages window's side: the catalogue shipped with the app, and installing and
//! removing packs in the app's data directory.

use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use packs::{Catalogue, Progress};
use serde::Serialize;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Emitter, Manager};

use crate::pipeline::{self, Control, Source};

/// Progress is sent to the window at most this often.
const EVERY: Duration = Duration::from_millis(100);

/// Where packs are installed.
pub fn dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_data_dir()?.join("packs"))
}

/// The catalogue bundled with the app as a resource.
pub fn catalogue(app: &AppHandle) -> Result<Catalogue, Box<dyn Error>> {
    let path = app
        .path()
        .resolve("catalogue.json", BaseDirectory::Resource)?;
    Ok(Catalogue::parse(&std::fs::read_to_string(path)?)?)
}

/// Installed packs, by name.
pub fn installed(app: &AppHandle) -> Vec<packs::Pack> {
    let read = || -> Result<_, Box<dyn Error>> { Ok(packs::installed(&dir(app)?)?) };
    let mut packs = read().unwrap_or_else(|e| {
        eprintln!("installed packs: {e}");
        Vec::new()
    });
    packs.sort_by(|a, b| a.name.cmp(&b.name));
    packs
}

/// Installs that are running or failed, by pack id.
#[derive(Default)]
pub struct Installs(Mutex<HashMap<String, Job>>);

#[derive(Clone, Serialize)]
struct Job {
    #[serde(skip)]
    cancel: Arc<AtomicBool>,
    running: bool,
    progress: Option<Progress>,
    failure: Option<Failure>,
}

/// Why an install stopped, for the window to explain.
#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Failure {
    Network { detail: String },
    Space { needed: u64, available: u64 },
    Checksum,
    Other { detail: String },
}

/// A pack as the window lists it.
#[derive(Serialize)]
pub struct Entry {
    /// The installed pack's entry if it is installed, so licences match the files.
    pack: packs::Pack,
    download_size: u64,
    installed_size: u64,
    installed: bool,
    /// The catalogue has another version of it.
    update: bool,
    active: bool,
    /// Bytes of an unfinished install already downloaded.
    downloaded: u64,
    job: Option<Job>,
}

#[tauri::command]
pub fn languages(app: AppHandle) -> Result<Vec<Entry>, String> {
    let catalogue = catalogue(&app).map_err(|e| e.to_string())?;
    let dir = dir(&app).map_err(|e| e.to_string())?;
    let installed = installed(&app);
    let active = app.state::<Control>().source.lock().unwrap().clone();
    let jobs = app.state::<Installs>().0.lock().unwrap().clone();
    let mut packs: Vec<packs::Pack> = installed.clone();
    packs.extend(
        catalogue
            .packs
            .iter()
            .filter(|p| !installed.iter().any(|i| i.id == p.id))
            .cloned(),
    );
    Ok(packs
        .into_iter()
        .map(|pack| Entry {
            download_size: pack.download_size(),
            installed_size: pack.installed_size(),
            installed: installed.iter().any(|i| i.id == pack.id),
            update: catalogue
                .get(&pack.id)
                .is_some_and(|p| p.version != pack.version),
            active: active.as_ref().and_then(Source::id) == Some(&pack.id),
            downloaded: packs::downloaded(&pack, &dir),
            job: jobs.get(&pack.id).cloned(),
            pack,
        })
        .collect())
}

#[tauri::command]
pub fn install(app: AppHandle, id: String) -> Result<(), String> {
    let pack = catalogue(&app)
        .map_err(|e| e.to_string())?
        .get(&id)
        .ok_or(format!("no pack {id}"))?
        .clone();
    let dir = dir(&app).map_err(|e| e.to_string())?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let installs = app.state::<Installs>();
        let mut jobs = installs.0.lock().unwrap();
        if jobs.get(&id).is_some_and(|j| j.running) {
            return Ok(());
        }
        jobs.insert(
            id.clone(),
            Job {
                cancel: cancel.clone(),
                running: true,
                progress: None,
                failure: None,
            },
        );
    }
    let _ = app.emit("languages", ());
    std::thread::spawn(move || {
        let mut sent = Instant::now();
        let mut last: Option<Progress> = None;
        let result = packs::install(
            &pack,
            &dir,
            |p| {
                let jobs = app.state::<Installs>();
                jobs.0.lock().unwrap().get_mut(&id).unwrap().progress = Some(p);
                let changed = last.is_none_or(|l| (l.file, l.stage) != (p.file, p.stage));
                if changed || sent.elapsed() >= EVERY {
                    sent = Instant::now();
                    let _ = app.emit("install", (&id, p));
                }
                last = Some(p);
            },
            &cancel,
        );
        let failure = match result {
            Ok(()) | Err(packs::Error::Cancelled) => None,
            Err(e @ packs::Error::Http(_)) => Some(Failure::Network {
                detail: e.to_string(),
            }),
            Err(packs::Error::Space { needed, available }) => {
                Some(Failure::Space { needed, available })
            }
            Err(packs::Error::Checksum(_)) => Some(Failure::Checksum),
            Err(e) => Some(Failure::Other {
                detail: e.to_string(),
            }),
        };
        {
            let installs = app.state::<Installs>();
            let mut jobs = installs.0.lock().unwrap();
            match failure {
                Some(failure) => {
                    let job = jobs.get_mut(&id).unwrap();
                    job.running = false;
                    job.failure = Some(failure);
                }
                None => drop(jobs.remove(&id)),
            }
        }
        crate::refresh(&app);
        let source = app.state::<Control>().source.lock().unwrap().clone();
        if source.is_none() {
            if let Some(pack) = installed(&app).into_iter().find(|p| p.id == id) {
                crate::choose_pack(&app, pack);
            }
        }
        let _ = app.emit("languages", ());
    });
    Ok(())
}

#[tauri::command]
pub fn cancel(app: AppHandle, id: String) {
    if let Some(job) = app.state::<Installs>().0.lock().unwrap().get(&id) {
        job.cancel.store(true, Ordering::Relaxed);
    }
}

/// Removes a pack, first switching to another installed one if it is running.
#[tauri::command]
pub fn remove(app: AppHandle, id: String) -> Result<(), String> {
    let dir = dir(&app).map_err(|e| e.to_string())?;
    app.state::<Installs>().0.lock().unwrap().remove(&id);
    let source = app.state::<Control>().source.lock().unwrap().clone();
    let done = {
        let app = app.clone();
        let id = id.clone();
        move || {
            if let Err(e) = packs::remove(&id, &dir) {
                eprintln!("removing {id}: {e}");
            }
            crate::refresh(&app);
            let _ = app.emit("languages", ());
        }
    };
    if source.as_ref().and_then(Source::id) == Some(&id) {
        let next = installed(&app).into_iter().find(|p| p.id != id);
        pipeline::start_after(&app, next.map(Source::Installed), done);
    } else {
        std::thread::spawn(done);
    }
    Ok(())
}
