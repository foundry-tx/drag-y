//! Drag-y desktop entry point. The app itself lives in the library (`app.rs`) so Android can share it.

// Don't open a console window on Windows.
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    chapter_splitter::app::run_desktop()
}
