mod pipeline;
mod settings;

use std::sync::atomic::Ordering;
use std::sync::Mutex;

use pipeline::Control;
use serde::Serialize;
use settings::{Settings, SIZES};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Wry,
};
use tauri_plugin_global_shortcut::ShortcutState;
use types::Caption;

/// Turns captions on and off from any app.
const SHORTCUT: &str = "CmdOrCtrl+Alt+Shift+C";

struct Shell {
    settings: Mutex<Settings>,
    moving: Mutex<bool>,
    items: Items,
}

struct Items {
    captions: CheckMenuItem<Wry>,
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
            "history" => {
                if let Err(e) = open_history(app) {
                    eprintln!("history: {e}");
                }
                return;
            }
            "quit" => return app.exit(0),
            id => match id.strip_prefix("size-").and_then(|i| i.parse().ok()) {
                Some(i) => s.size = i,
                None => return,
            },
        }
    }
    if let Err(e) = apply(app) {
        eprintln!("settings: {e}");
    }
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
    let i = &shell.items;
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
    drop(s);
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

fn open_history(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    app.show()?;
    let window = match app.get_webview_window("history") {
        Some(window) => window,
        None => WebviewWindowBuilder::new(app, "history", WebviewUrl::App("history.html".into()))
            .title("History")
            .inner_size(560.0, 640.0)
            .build()?,
    };
    window.set_focus()
}

fn tray(app: &AppHandle) -> tauri::Result<Items> {
    let check = |id: &str, text: &str, accelerator: Option<&str>| {
        CheckMenuItem::with_id(app, id, text, true, false, accelerator)
    };
    let items = Items {
        captions: check("captions", "Captions", Some(SHORTCUT))?,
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
        &[
            &items.captions,
            &PredefinedMenuItem::separator(app)?,
            &items.readings,
            &items.roman,
            &items.translation,
            &sizes,
            &PredefinedMenuItem::separator(app)?,
            &items.moving,
            &MenuItem::with_id(app, "history", "History", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip(&app.package_info().name)
        .menu(&menu)
        .on_menu_event(|app, event| choose(app, event.id.as_ref()))
        .build(app)?;
    Ok(items)
}

fn main() {
    let pack = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("PACK").ok());

    #[allow(unused_mut)]
    let mut app = tauri::Builder::default()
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
        .invoke_handler(tauri::generate_handler![get_view, problem, history, menu])
        .setup(|app| {
            let handle = app.handle().clone();
            let settings = Settings::load(&handle);
            place(&app.get_webview_window("main").unwrap(), settings.frame)?;
            app.manage(Control::default());
            app.manage(Shell {
                settings: Mutex::new(settings),
                moving: Mutex::new(false),
                items: tray(&handle)?,
            });
            apply(&handle)?;

            #[cfg(debug_assertions)]
            debug_hook(handle.clone());

            std::thread::spawn(move || {
                if let Err(e) = pipeline::run(pack, handle.clone()) {
                    eprintln!("pipeline: {e}");
                    pipeline::report(&handle, Some(e.to_string()));
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    // Must be set before launch: a window created while the app is still a regular app
    // does not join other apps' full-screen Spaces, even if the policy changes afterwards.
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    app.run(|_, _| {});
}

/// Reads menu item ids, or captions as JSON, from stdin, for driving the app from a script
/// in debug builds.
#[cfg(debug_assertions)]
fn debug_hook(app: AppHandle) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            match serde_json::from_str::<Caption>(&line) {
                Ok(caption) => drop(app.emit("caption", caption)),
                Err(_) => choose(&app, line.trim()),
            }
        }
    });
}
