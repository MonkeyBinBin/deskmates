// src-tauri/src/main.rs
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod parser;
mod scanner;

use notify_debouncer_mini::{new_debouncer, notify::RecursiveMode, DebounceEventResult};
use std::time::Duration;
use tauri::Emitter;

/// Frontend can request a scan on demand.
#[tauri::command]
fn get_sessions() -> Vec<model::SessionView> {
    scanner::scan_all()
}

/// Toggle window between "pinned on top" and "sunk to desktop".
/// NOTE: true desktop-icon-level sinking is NOT reliably exposed by Tauri's
/// standard API. always_on_top(true/false) works for the "pin on top" half.
/// For the desktop-background level you likely need a small native call
/// (NSWindow.level) via a Tauri plugin or objc — flagged as TODO, verify.
#[tauri::command]
fn set_pinned(window: tauri::Window, pinned: bool) -> Result<(), String> {
    window.set_always_on_top(pinned).map_err(|e| e.to_string())?;
    window
        .set_visible_on_all_workspaces(pinned)
        .map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_sessions, set_pinned])
        .setup(|app| {
            let handle = app.handle().clone();

            // --- FSEvents watcher over both session roots -------------------
            let home = dirs::home_dir().unwrap();
            let roots = [
                home.join(".claude").join("projects"),
                home.join(".codex").join("sessions"),
            ];

            std::thread::spawn(move || {
                let h2 = handle.clone();
                let mut debouncer = new_debouncer(
                    Duration::from_millis(400),
                    move |res: DebounceEventResult| {
                        if res.is_ok() {
                            let sessions = scanner::scan_all();
                            let _ = h2.emit("sessions-updated", sessions);
                        }
                    },
                )
                .expect("debouncer init");

                for root in &roots {
                    if root.exists() {
                        let _ = debouncer
                            .watcher()
                            .watch(root, RecursiveMode::Recursive);
                    }
                }

                // --- polling fallback: re-scan every 5s -----------------------
                // FSEvents can miss events on cloud-synced dirs; poll covers it.
                loop {
                    std::thread::sleep(Duration::from_secs(5));
                    let sessions = scanner::scan_all();
                    let _ = handle.emit("sessions-updated", sessions);
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
