//! Android glue: the parts of Drag-y that desktop does with `rfd` and `xdg-open`.
//!
//! Android has no file dialog library and no plain file paths for books the user owns, so the Java side
//! (`android/app/src/main/java/.../MainActivity.java`) runs the Storage Access Framework pickers:
//!
//! * **open**: `ACTION_OPEN_DOCUMENT` (or "Open with" / "Share" from another app); the book is copied into the
//!   app's private `files/imports/` folder and Rust is told the path.
//! * **save**: Rust writes the chapters into the app's private `files/out/` folder, then asks Java to copy them to
//!   a place the user picks (`ACTION_CREATE_DOCUMENT` for one file, `ACTION_OPEN_DOCUMENT_TREE` for several).
//!
//! Java -> Rust results arrive through the `nativeOn*` functions at the bottom and are queued as [`Event`]s
//! that the UI drains every frame.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use android_activity::AndroidApp;
use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jint, jobject};
use jni::{JNIEnv, JavaVM};

/// What the Java side reports back.
pub enum Event {
    /// A book was picked (or opened from another app) and copied here.
    Book(PathBuf),
    /// Chapters were copied to the place the user chose. `count < 0`: the user backed out of the picker.
    Exported { count: i32, error: Option<String> },
    /// Something failed on the Java side (reading the picked file, launching a picker).
    Failed(String),
}

struct Bridge {
    vm: JavaVM,
    activity: GlobalRef,
    files: PathBuf,
}

static BRIDGE: OnceLock<Bridge> = OnceLock::new();
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static CONTEXT: OnceLock<eframe::egui::Context> = OnceLock::new();

/// Call once from `android_main`, before the UI starts.
pub fn init(app: &AndroidApp) {
    let files = app.internal_data_path().unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
    // `std::env::temp_dir()` is /data/local/tmp on Android, which apps cannot write to. The engine uses it for
    // the temporary PDF made from an EPUB.
    let tmp = files.join("tmp");
    let _ = std::fs::create_dir_all(&tmp);
    // SAFETY: runs at start-up, before the app starts any other thread that reads the environment.
    unsafe { std::env::set_var("TMPDIR", &tmp) };

    // SAFETY: both pointers come from android-activity and stay valid for the life of the process.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.expect("no JavaVM");
    let activity = {
        let mut env = vm.attach_current_thread().expect("cannot attach to the JVM");
        let raw = app.activity_as_ptr() as jobject;
        env.new_global_ref(unsafe { JObject::from_raw(raw) }).expect("cannot keep the activity")
    };
    let _ = BRIDGE.set(Bridge { vm, activity, files });
}

/// The app's private files folder (`Context.getFilesDir()`).
pub fn files_dir() -> PathBuf {
    BRIDGE.get().map_or_else(|| PathBuf::from("/data/local/tmp"), |b| b.files.clone())
}

/// Where chapters are written before they are copied to the user's chosen place.
pub fn out_dir() -> PathBuf {
    files_dir().join("out")
}

/// Lets Java callbacks wake the UI.
pub fn set_context(ctx: eframe::egui::Context) {
    let _ = CONTEXT.set(ctx);
}

/// Everything Java has reported since the last call.
pub fn drain() -> Vec<Event> {
    std::mem::take(&mut *EVENTS.lock().unwrap_or_else(|e| e.into_inner()))
}

fn push(event: Event) {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push(event);
    if let Some(ctx) = CONTEXT.get() {
        ctx.request_repaint();
    }
}

fn call<R>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<R>) -> Result<R, String> {
    let bridge = BRIDGE.get().ok_or("the Android bridge is not ready")?;
    let mut env = bridge.vm.attach_current_thread().map_err(|e| e.to_string())?;
    let result = f(&mut env, bridge.activity.as_obj());
    if result.is_err() {
        let _ = env.exception_clear();
    }
    result.map_err(|e| e.to_string())
}

/// Show the system file picker for a PDF or EPUB. The answer arrives as `Event::Book`.
pub fn pick_book() {
    if let Err(e) = call(|env, activity| env.call_method(activity, "pickBook", "()V", &[]).map(|_| ())) {
        push(Event::Failed(format!("Could not open the file picker: {e}")));
    }
}

/// Copy finished files to a place the user picks: a save dialog for one file, a folder picker (with a new
/// folder called `folder_name` inside) for several. The answer arrives as `Event::Exported`.
pub fn export(folder_name: &str, files: &[PathBuf]) {
    let result = call(|env, activity| {
        let string_class = env.find_class("java/lang/String")?;
        let array = env.new_object_array(files.len() as jint, &string_class, JObject::null())?;
        for (i, file) in files.iter().enumerate() {
            let path = env.new_string(file.to_string_lossy())?;
            env.set_object_array_element(&array, i as jint, &path)?;
        }
        let name = env.new_string(folder_name)?;
        env.call_method(
            activity,
            "exportFiles",
            "(Ljava/lang/String;[Ljava/lang/String;)V",
            &[JValue::Object(&name), JValue::Object(&array)],
        )?;
        Ok(())
    });
    if let Err(e) = result {
        push(Event::Failed(format!("Could not open the save dialog: {e}")));
    }
}

/// Delete old imported books (called when a new one is loaded; the open book's file is kept).
pub fn clean_imports(keep: &Path) {
    let dir = files_dir().join("imports");
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if !keep.starts_with(&path) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

// ---------------------------------------------------------------- called from Java (MainActivity)

fn text(env: &mut JNIEnv, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s).ok().map(String::from)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_foundrytx_dragy_MainActivity_nativeOnBook(mut env: JNIEnv, _class: JClass, path: JString) {
    if let Some(path) = text(&mut env, &path) {
        push(Event::Book(PathBuf::from(path)));
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_foundrytx_dragy_MainActivity_nativeOnExported(
    mut env: JNIEnv,
    _class: JClass,
    count: jint,
    error: JString,
) {
    let error = text(&mut env, &error);
    push(Event::Exported { count, error });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_foundrytx_dragy_MainActivity_nativeOnError(mut env: JNIEnv, _class: JClass, message: JString) {
    let message = text(&mut env, &message).unwrap_or_else(|| "Something went wrong.".into());
    push(Event::Failed(message));
}
