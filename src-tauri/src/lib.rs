mod commands;
mod converter;

use converter::ConversionManager;

pub fn run() {
    use_bundled_ffmpeg();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// The FFmpeg that ships inside the app (an "ffmpeg" folder next to the exe,
/// put there by scripts/build-msix.ps1) is used when the user has none of
/// their own: it goes at the END of PATH, so an FFmpeg the user installed
/// still comes first (their own build replaces ours, as the LGPL asks).
/// Every place that runs "ffmpeg" or "ffprobe" goes through PATH.
fn use_bundled_ffmpeg() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(dir) = exe.parent() else { return };
    let ff = dir.join("ffmpeg");
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if !ff.join(name).is_file() {
        return;
    }
    let sep = if cfg!(windows) { ";" } else { ":" };
    let old = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}{}{}", old, sep, ff.display()));
}
