mod pipeline;

use tauri::{Manager, PhysicalPosition};

fn main() {
    let pack = std::env::args()
        .nth(1)
        .expect("usage: overlay <language-pack.json>");
    let pack = pipeline::Pack::open(&pack).expect("language pack");

    #[allow(unused_mut)]
    let mut app = tauri::Builder::default()
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            window.set_ignore_cursor_events(true)?;

            if let Some(monitor) = window.primary_monitor()? {
                let area = monitor.work_area();
                let size = window.outer_size()?;
                window.set_position(PhysicalPosition::new(
                    area.position.x + (area.size.width as i32 - size.width as i32) / 2,
                    area.position.y + area.size.height as i32 - size.height as i32,
                ))?;
            }

            let handle = app.handle().clone();
            std::thread::spawn(move || {
                if let Err(e) = pipeline::run(pack, handle) {
                    eprintln!("pipeline: {e}");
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
