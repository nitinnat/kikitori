mod languages;
mod pipeline;
mod settings;

use std::sync::atomic::Ordering;
use std::sync::Mutex;

use pipeline::{Control, Source, Status};
use serde::Serialize;
use settings::{Settings, SIZES};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Wry,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::ShortcutState;
use types::Caption;

/// Turns captions on and off from any app.
const SHORTCUT: &str = "CmdOrCtrl+Alt+Shift+C";

/// Shown next to the tray icon while a pack's models load.
const LOADING: &str = "Loading...";

struct Shell {
    settings: Mutex<Settings>,
    moving: Mutex<bool>,
    items: Mutex<Items>,
}

struct Items {
    captions: CheckMenuItem<Wry>,
    /// One per installed pack, by id.
    packs: Vec<(String, CheckMenuItem<Wry>)>,
    readings: CheckMenuItem<Wry>,
    roman: CheckMenuItem<Wry>,
    translation: CheckMenuItem<Wry>,
    sizes: Vec<CheckMenuItem<Wry>>,
    moving: CheckMenuItem<Wry>,
}

/// What the caption page needs to know to draw.
#[derive(Clone, Serialize)]
struct View {
    captions: bool,
    readings: bool,
    roman: bool,
    translation: bool,
    scale: f64,
    moving: bool,
}

fn view(app: &AppHandle) -> View {
    let shell = app.state::<Shell>();
    let s = shell.settings.lock().unwrap();
    let view = View {
        captions: s.captions,
        readings: s.readings,
        roman: s.roman,
        translation: s.translation,
        scale: SIZES[s.size].1,
        moving: *shell.moving.lock().unwrap(),
    };
    view
}

#[tauri::command]
fn get_view(app: AppHandle) -> View {
    view(&app)
}

#[tauri::command]
fn problem(control: tauri::State<Control>) -> Option<String> {
    control.problem.lock().unwrap().clone()
}

#[tauri::command]
fn status(control: tauri::State<Control>) -> Status {
    control.status.lock().unwrap().clone()
}

#[tauri::command]
fn history(control: tauri::State<Control>) -> Vec<Caption> {
    control.history.lock().unwrap().iter().cloned().collect()
}

#[tauri::command]
fn menu(app: AppHandle, id: String) {
    choose(&app, &id);
}

/// Acts on a menu item, the shortcut, or the caption page's Done button.
fn choose(app: &AppHandle, id: &str) {
    let shell = app.state::<Shell>();
    {
        let mut s = shell.settings.lock().unwrap();
        match id {
            "captions" => s.captions = !s.captions,
            "readings" => s.readings = !s.readings,
            "roman" => s.roman = !s.roman,
            "translation" => s.translation = !s.translation,
            "move" => {
                let mut moving = shell.moving.lock().unwrap();
                *moving = !*moving;
            }
            "history" | "languages" => {
                drop(s);
                if let Err(e) = open(app, id) {
                    eprintln!("{id}: {e}");
                }
                return;
            }
            "copy" => {
                drop(s);
                if let Some(text) = pipeline::last_line(app) {
                    if let Err(e) = app.clipboard().write_text(text) {
                        eprintln!("copy: {e}");
                    }
                }
                return;
            }
            "quit" => return app.exit(0),
            id => {
                if let Some(id) = id.strip_prefix("pack:") {
                    drop(s);
                    if let Some(pack) = languages::installed(app).into_iter().find(|p| p.id == id) {
                        choose_pack(app, pack);
                    }
                    return;
                }
                match id.strip_prefix("size-").and_then(|i| i.parse().ok()) {
                    Some(i) => s.size = i,
                    None => return,
                }
            }
        }
    }
    if let Err(e) = apply(app) {
        eprintln!("settings: {e}");
    }
}

/// Runs an installed pack and remembers it.
fn choose_pack(app: &AppHandle, pack: packs::Pack) {
    app.state::<Shell>().settings.lock().unwrap().pack = Some(pack.id.clone());
    pipeline::start(app, Some(Source::Installed(pack)));
    if let Err(e) = apply(app) {
        eprintln!("settings: {e}");
    }
    let _ = app.emit("languages", ());
}

/// Rebuilds the tray menu, after packs were installed or removed.
fn refresh(app: &AppHandle) {
    let rebuild = || -> tauri::Result<()> {
        let (menu, items) = tray_menu(app)?;
        app.tray_by_id("tray").unwrap().set_menu(Some(menu))?;
        *app.state::<Shell>().items.lock().unwrap() = items;
        apply(app)
    };
    if let Err(e) = rebuild() {
        eprintln!("menu: {e}");
    }
}

fn show_status(app: &AppHandle, status: &Status) {
    let title = matches!(status, Status::Loading(_)).then_some(LOADING);
    let tray = app.tray_by_id("tray").unwrap();
    // Not waiting for the main thread: it waits for the pipeline while the app exits.
    let _ = app.run_on_main_thread(move || {
        if let Err(e) = tray.set_title(title) {
            eprintln!("tray: {e}");
        }
    });
}

/// Makes the menu, the caption window, capture and the saved settings match the state.
fn apply(app: &AppHandle) -> tauri::Result<()> {
    let shell = app.state::<Shell>();
    let moving = *shell.moving.lock().unwrap();
    let window = app.get_webview_window("main").unwrap();
    if moving {
        let position = window.outer_position()?;
        let size = window.inner_size()?;
        place(
            &window,
            Some((position.x, position.y, size.width, size.height)),
        )?;
    }
    window.set_ignore_cursor_events(!moving)?;
    window.set_resizable(moving)?;

    let mut s = shell.settings.lock().unwrap();
    let i = shell.items.lock().unwrap();
    let source = app.state::<Control>().source.lock().unwrap().clone();
    for (id, item) in &i.packs {
        item.set_checked(source.as_ref().and_then(Source::id) == Some(id))?;
    }
    i.captions.set_checked(s.captions)?;
    i.readings.set_checked(s.readings)?;
    i.roman.set_checked(s.roman)?;
    i.translation.set_checked(s.translation)?;
    for (n, item) in i.sizes.iter().enumerate() {
        item.set_checked(n == s.size)?;
    }
    i.moving.set_checked(moving)?;
    app.state::<Control>()
        .listening
        .store(s.captions, Ordering::Relaxed);

    let position = window.outer_position()?;
    let size = window.inner_size()?;
    s.frame = Some((position.x, position.y, size.width, size.height));
    s.save(app);
    drop((s, i));
    app.emit("view", view(app))
}

/// Puts the caption window at `frame` if its centre is on a screen, and otherwise centres it
/// at the bottom of the main screen.
fn place(window: &WebviewWindow, frame: Option<(i32, i32, u32, u32)>) -> tauri::Result<()> {
    if let Some((x, y, width, height)) = frame {
        let (cx, cy) = (x + width as i32 / 2, y + height as i32 / 2);
        let visible = window.available_monitors()?.iter().any(|m| {
            let a = m.work_area();
            (a.position.x..a.position.x + a.size.width as i32).contains(&cx)
                && (a.position.y..a.position.y + a.size.height as i32).contains(&cy)
        });
        if visible {
            window.set_size(PhysicalSize::new(width, height))?;
            return window.set_position(PhysicalPosition::new(x, y));
        }
    }
    if let Some(monitor) = window.primary_monitor()? {
        let area = monitor.work_area();
        let size = window.outer_size()?;
        let width = size.width.min(area.size.width);
        window.set_size(PhysicalSize::new(width, size.height))?;
        window.set_position(PhysicalPosition::new(
            area.position.x + (area.size.width as i32 - width as i32) / 2,
            area.position.y + area.size.height as i32 - size.height as i32,
        ))?;
    }
    Ok(())
}

/// Opens the window `label`, `history` or `languages`, or brings it to the front.
fn open(app: &AppHandle, label: &str) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    app.show()?;
    let window = match app.get_webview_window(label) {
        Some(window) => window,
        None => {
            let (title, width, height) = match label {
                "history" => ("History", 560.0, 640.0),
                _ => ("Languages", 640.0, 720.0),
            };
            WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("{label}.html").into()))
                .title(title)
                .inner_size(width, height)
                .build()?
        }
    };
    window.set_focus()
}

fn tray_menu(app: &AppHandle) -> tauri::Result<(Menu<Wry>, Items)> {
    let check = |id: &str, text: &str, accelerator: Option<&str>| {
        CheckMenuItem::with_id(app, id, text, true, false, accelerator)
    };
    let items = Items {
        captions: check("captions", "Captions", Some(SHORTCUT))?,
        packs: languages::installed(app)
            .into_iter()
            .map(|p| {
                Ok((
                    p.id.clone(),
                    check(&format!("pack:{}", p.id), &p.name, None)?,
                ))
            })
            .collect::<tauri::Result<_>>()?,
        readings: check("readings", "Readings", None)?,
        roman: check("roman", "Romanization", None)?,
        translation: check("translation", "Translation", None)?,
        sizes: SIZES
            .iter()
            .enumerate()
            .map(|(n, (label, _))| check(&format!("size-{n}"), label, None))
            .collect::<tauri::Result<_>>()?,
        moving: check("move", "Move caption", None)?,
    };
    let sizes = Submenu::new(app, "Text size", true)?;
    for item in &items.sizes {
        sizes.append(item)?;
    }
    let menu = Menu::with_items(
        app,
        &[&items.captions, &PredefinedMenuItem::separator(app)?],
    )?;
    for (_, item) in &items.packs {
        menu.append(item)?;
    }
    menu.append_items(&[
        &MenuItem::with_id(app, "languages", "Languages...", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &items.readings,
        &items.roman,
        &items.translation,
        &sizes,
        &PredefinedMenuItem::separator(app)?,
        &items.moving,
        &MenuItem::with_id(app, "history", "History", true, None::<&str>)?,
        &MenuItem::with_id(app, "copy", "Copy last line", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
    ])?;
    Ok((menu, items))
}

fn main() {
    let pack = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("PACK").ok());

    #[allow(unused_mut)]
    let mut app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcut(SHORTCUT)
                .unwrap()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        choose(app, "captions");
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            get_view,
            problem,
            status,
            history,
            menu,
            languages::languages,
            languages::install,
            languages::cancel,
            languages::remove,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let settings = Settings::load(&handle);
            place(&app.get_webview_window("main").unwrap(), settings.frame)?;
            let installed = languages::installed(&handle);
            let source = match pack {
                Some(path) => Some(Source::File(path)),
                None => installed
                    .iter()
                    .find(|p| settings.pack.as_ref() == Some(&p.id))
                    .or(installed.first())
                    .cloned()
                    .map(Source::Installed),
            };
            app.manage(Control::new(&handle));
            app.manage(languages::Installs::default());
            let (menu, items) = tray_menu(&handle)?;
            TrayIconBuilder::with_id("tray")
                .icon_templated(tauri::include_image!("icons/tray.png"))
                .tooltip(&app.package_info().name)
                .menu(&menu)
                .on_menu_event(|app, event| choose(app, event.id.as_ref()))
                .build(app)?;
            app.manage(Shell {
                settings: Mutex::new(settings),
                moving: Mutex::new(false),
                items: Mutex::new(items),
            });
            if source.is_none() {
                open(&handle, "languages")?;
            }
            pipeline::start(&handle, source);
            apply(&handle)?;

            #[cfg(debug_assertions)]
            debug_hook(handle.clone());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // Must be set before launch: a window created while the app is still a regular app
    // does not join other apps' full-screen Spaces, even if the policy changes afterwards.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    app.run(|app, event| {
        // However the app ends: exiting with a model loaded trips an assertion in llama.cpp's
        // Metal teardown.
        if let RunEvent::Exit = event {
            pipeline::stop(app);
        }
    });
}

/// Reads menu item ids, captions as JSON, or `eval <window> <script>`, from stdin, for
/// driving the app from a script in debug builds.
#[cfg(debug_assertions)]
fn debug_hook(app: AppHandle) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if let Some((label, script)) =
                line.strip_prefix("eval ").and_then(|l| l.split_once(' '))
            {
                if let Some(window) = app.get_webview_window(label) {
                    let _ = window.eval(script);
                }
                continue;
            }
            match serde_json::from_str::<Caption>(&line) {
                Ok(caption) => drop(app.emit("caption", caption)),
                Err(_) => choose(&app, line.trim()),
            }
        }
    });
}
