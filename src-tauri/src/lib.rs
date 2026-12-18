#[cfg(target_os = "android")]
mod android_files;
mod commands;
mod converter;
mod licensing;
#[cfg(target_os = "macos")]
mod mac;

use converter::ConversionManager;

/// The app's own files (the purchase cache). On Android, its "files" folder.
#[cfg(target_os = "android")]
pub(crate) fn data_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    use tauri::Manager;
    let dir = app.path().app_local_data_dir().expect("no app data folder").join("files");
    std::fs::create_dir_all(&dir).ok();
    dir
}

/// The app's own files on the Mac (the purchase cache), inside its sandbox.
#[cfg(target_os = "macos")]
pub(crate) fn data_dir(app: &tauri::AppHandle) -> std::path::PathBuf {
    use tauri::Manager;
    let dir = app.path().app_local_data_dir().expect("no app data folder");
    std::fs::create_dir_all(&dir).ok();
    dir
}

/// "android" on the phone build, "desktop" elsewhere. The page hides what a
/// phone cannot do (watched folders, the output folder, hardware encoders).
#[tauri::command]
fn platform() -> &'static str {
    if cfg!(target_os = "android") { "android" } else { "desktop" }
}

/// Android: MainActivity paints the strips behind the status bar and the
/// navigation bar in the theme's colour and flips their icons, or light-mode
/// icons vanish on a light strip (copied from ROM Reaper).
#[cfg(target_os = "android")]
#[tauri::command]
fn set_window_theme(webview: tauri::Webview, theme: String) -> Result<(), String> {
    let light = theme == "light";
    webview
        .with_webview(move |platform| {
            platform.jni_handle().exec(move |env, activity, _webview| {
                let arg = jni::objects::JValue::Bool(light as jni::sys::jboolean);
                if env.call_method(activity, "setAppTheme", "(Z)V", &[arg]).is_err() {
                    let _ = env.exception_clear();
                }
            });
        })
        .map_err(|e| e.to_string())
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
#[tauri::command]
fn set_window_theme(theme: String) -> Result<(), String> {
    let _ = theme;
    Ok(())
}

/// Opens a web address in the phone's or computer's browser (Settings rows).
#[tauri::command]
fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let parsed: tauri::Url = url
        .parse()
        .map_err(|_| "That is not a web address.".to_string())?;
    if !matches!(parsed.scheme(), "https" | "http" | "mailto") {
        return Err("Only web addresses can be opened.".to_string());
    }
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(not(target_os = "android"))]
    use_bundled_ffmpeg();
    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default();
    // Android: the Play purchase, and the phone's own file picker.
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(android_files::init());
    }
    #[cfg(any(target_os = "macos", all(target_os = "android", not(huawei))))]
    {
        builder = builder.plugin(tauri_plugin_iap::init());
    }
    // The Mac: the window opens where and as big as it was left.
    #[cfg(target_os = "macos")]
    {
        builder = builder.plugin(tauri_plugin_window_state::Builder::default().build());
    }
    // The AppGallery build: HUAWEI IAP in place of Google Play's.
    #[cfg(all(target_os = "android", huawei))]
    {
        builder = builder.plugin(licensing::huawei::init());
    }
    builder
        .setup(|#[allow(unused_variables)] app| {
            #[cfg(target_os = "macos")]
            mac::restore_folders(app.handle());
            #[cfg(target_os = "android")]
            {
                android_files::clean_cache(app.handle());
                android_files::setup_ffmpeg(app.handle());
            }
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .manage(ConversionManager::new())
        .invoke_handler(tauri::generate_handler![
            commands::add_conversion,
            commands::start_queued_conversion,
            commands::cancel_conversion,
            commands::remove_conversion,
            commands::get_conversions,
            commands::probe_file,
            commands::check_ffmpeg,
            commands::check_ffprobe,
            commands::check_hwaccel,
            commands::get_default_output_dir,
            commands::show_in_folder,
            commands::reveal_file,
            commands::list_media_files,
            commands::extract_thumbnails,
            commands::extract_single_frame,
            commands::generate_preview_video,
            commands::read_file_bytes,
            commands::estimate_output_size,
            commands::app_version,
            commands::open_with_default_app,
            platform,
            open_url,
            #[cfg(not(target_os = "macos"))]
            set_window_theme,
            #[cfg(target_os = "macos")]
            mac::set_window_theme,
            #[cfg(target_os = "macos")]
            mac::usage,
            #[cfg(target_os = "macos")]
            mac::cache_size,
            #[cfg(target_os = "macos")]
            mac::remember_folder,
            licensing::store_build,
            licensing::dev_build,
            licensing::iap_status,
            licensing::iap_price,
            licensing::iap_start_trial,
            licensing::iap_buy,
            licensing::iap_restore,
            #[cfg(target_os = "android")]
            android_files::android_pick_files,
            #[cfg(target_os = "android")]
            android_files::android_view_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// The FFmpeg that ships inside the app (an "ffmpeg" folder next to the exe,
/// put there by scripts/build-msix.ps1) is used when the user has none of
/// their own: it goes at the END of PATH, so an FFmpeg the user installed
/// still comes first (their own build replaces ours, as the LGPL asks).
/// Every place that runs "ffmpeg" or "ffprobe" goes through PATH.
#[cfg(not(target_os = "android"))]
fn use_bundled_ffmpeg() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(dir) = exe.parent() else { return };
    // The Mac App Store version has ffmpeg and ffprobe beside the app's own
    // program in Contents/MacOS (scripts/mac-ffmpeg, scripts/build-mas.sh).
    let ff = if cfg!(target_os = "macos") { dir.to_path_buf() } else { dir.join("ffmpeg") };
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if !ff.join(name).is_file() {
        return;
    }
    let sep = if cfg!(windows) { ";" } else { ":" };
    let old = std::env::var("PATH").unwrap_or_default();
    // The Mac App Store version always runs its own: it is the one signed to
    // run inside the app's sandbox.
    if cfg!(target_os = "macos") {
        std::env::set_var("PATH", format!("{}{}{}", ff.display(), sep, old));
        return;
    }
    std::env::set_var("PATH", format!("{}{}{}", old, sep, ff.display()));
}
