//! Drag-y: read a PDF/EPUB, find the chapters, write one PDF per chapter.
//! `engine` is UI-independent; `app` is the egui front end shared by desktop and Android.

pub mod app;
pub mod engine;

#[cfg(target_os = "android")]
pub mod android;

/// Entry point GameActivity calls on a new thread (the Android counterpart of `main`).
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("drag-y"));
    std::panic::set_hook(Box::new(|info| log::error!("panic: {info}")));
    android::init(&app);
    if let Err(e) = app::run_android(app) {
        log::error!("eframe stopped: {e}");
    }
}
