// Android: the files the user picks, FFmpeg itself, and where converted files go.
//
// The phone's side of the picking and saving is FormatFilesPlugin.kt in the
// Android project; this file asks it over Tauri's plugin bridge.
//
// FFmpeg and FFprobe ship inside the app as libffmpeg.so and libffprobe.so
// (scripts/android-ffmpeg/build.sh). Android unpacks them into the app's native
// library folder, the one place an app may run a program it brought. The rest
// of the app runs "ffmpeg" and "ffprobe" by name through PATH, so at start a
// folder of links with those names is made and put first on PATH.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{AppHandle, Manager, Wry};

static HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

pub fn init() -> TauriPlugin<Wry> {
    Builder::new("formatfiles")
        .setup(|_app, api| {
            let handle = api.register_android_plugin("com.eeriegoesd.formatreaper", "FormatFilesPlugin")?;
            let _ = HANDLE.set(handle);
            Ok(())
        })
        .build()
}

fn call<T: serde::de::DeserializeOwned>(command: &str, args: impl Serialize) -> Result<T, String> {
    HANDLE
        .get()
        .ok_or_else(|| "The phone's files are not ready yet.".to_string())?
        .run_mobile_plugin(command, args)
        .map_err(|e| e.to_string())
}

/// The folder Android unpacked the app's own libraries into: the folder of
/// this very library, read from the process's memory map.
fn native_lib_dir() -> Option<PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines()
        .filter_map(|l| l.split_whitespace().nth(5))
        .find(|p| p.ends_with("/libformat_reaper_lib.so"))
        .and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
}

/// Links named ffmpeg and ffprobe in the app's own folder, first on PATH.
pub fn setup_ffmpeg(app: &AppHandle) {
    let Some(libs) = native_lib_dir() else { return };
    let Ok(data) = app.path().app_local_data_dir() else { return };
    let bin = data.join("files").join("bin");
    let _ = std::fs::create_dir_all(&bin);
    for (name, lib) in [("ffmpeg", "libffmpeg.so"), ("ffprobe", "libffprobe.so")] {
        let link = bin.join(name);
        // The library folder's name changes with every update, so the link is
        // made fresh each time.
        let _ = std::fs::remove_file(&link);
        let _ = std::os::unix::fs::symlink(libs.join(lib), &link);
    }
    let old = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{}", bin.display(), old));
    // Size estimates write test clips to the temp folder; an app cannot write
    // to the phone's shared one (/data/local/tmp).
    if let Ok(cache) = app.path().app_cache_dir() {
        let tmp = cache.join("tmp");
        let _ = std::fs::create_dir_all(&tmp);
        std::env::set_var("TMPDIR", tmp);
    }
}

/// Where converted files are written before they are copied to Download.
pub fn work_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("converted");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Clears the copies of picked files and the converted files left in the
/// cache from the last time the app ran.
pub fn clean_cache(app: &AppHandle) {
    if let Ok(cache) = app.path().app_cache_dir() {
        let _ = std::fs::remove_dir_all(cache.join("picked"));
        let _ = std::fs::remove_dir_all(cache.join("converted"));
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Picked {
    pub path: String,
    pub name: String,
}

#[derive(Deserialize)]
struct PickedList {
    files: Vec<Picked>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Saved {
    pub uri: String,
    pub name: String,
}

/// The phone's picker. Each file comes back as a copy in the app's cache.
#[tauri::command]
pub async fn android_pick_files() -> Result<Vec<Picked>, String> {
    tauri::async_runtime::spawn_blocking(|| call::<PickedList>("pickFiles", serde_json::json!({})))
        .await
        .map_err(|e| e.to_string())?
        .map(|l| l.files)
}

/// Copies a converted file to Download/Format Reaper.
pub fn export(path: &Path, name: &str) -> Result<Saved, String> {
    call(
        "exportFile",
        serde_json::json!({ "path": path.to_string_lossy(), "name": name }),
    )
}

/// Opens a saved file in the phone's app for that kind of file.
#[tauri::command]
pub async fn android_view_file(uri: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || call::<serde_json::Value>("viewFile", serde_json::json!({ "uri": uri })))
        .await
        .map_err(|e| e.to_string())?
        .map(|_| ())
}
