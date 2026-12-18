// The Mac App Store version's own parts: the usage line in the footer, the
// title bar following the app's theme, the real home folder, and the folders
// the user picked, remembered so they still work after the app is opened
// again (a sandboxed app loses a picked folder when it quits unless it keeps
// a bookmark to it).

use std::collections::BTreeMap;
use std::path::PathBuf;

use base64::Engine;
use objc2_foundation::{
    NSData, NSString, NSURLBookmarkCreationOptions, NSURLBookmarkResolutionOptions, NSURL,
};
use tauri::AppHandle;

/// The real home folder (/Users/name). Inside the sandbox HOME is the app's
/// own container, which is not where anyone looks for their files.
pub fn real_home() -> Option<PathBuf> {
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if pw.is_null() || (*pw).pw_dir.is_null() {
            return None;
        }
        let dir = std::ffi::CStr::from_ptr((*pw).pw_dir).to_string_lossy().to_string();
        Some(PathBuf::from(dir))
    }
}

/// What the app itself is costing the Mac right now: share of the processor
/// since the last look, and share of the memory in use (Job Yard's reading).
#[tauri::command]
pub fn usage() -> (String, String) {
    use std::sync::Mutex;
    use std::time::Instant;

    static LAST: Mutex<Option<(u64, Instant)>> = Mutex::new(None);

    unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        // The third argument is void**, so the STRUCT pointer is cast to it.
        let ok = libc::proc_pid_rusage(
            std::process::id() as i32,
            libc::RUSAGE_INFO_V2,
            &mut info as *mut _ as *mut *mut libc::c_void,
        ) == 0;
        if !ok {
            return ("n/a".into(), "n/a".into());
        }

        let busy = info.ri_user_time + info.ri_system_time;
        let now = Instant::now();
        let cores = libc::sysconf(libc::_SC_NPROCESSORS_ONLN).max(1) as f64;

        let cpu = {
            let mut slot = LAST.lock().unwrap();
            let share = match *slot {
                Some((was_busy, was_at)) => {
                    let elapsed = now.duration_since(was_at).as_secs_f64();
                    if elapsed <= 0.0 {
                        0.0
                    } else {
                        let spent = busy.saturating_sub(was_busy) as f64 / 1_000_000_000.0;
                        (spent / elapsed / cores * 100.0).clamp(0.0, 100.0)
                    }
                }
                None => 0.0,
            };
            *slot = Some((busy, now));
            format!("{share:.1}%")
        };

        let mut total: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let got = libc::sysctlbyname(
            b"hw.memsize\0".as_ptr() as *const _,
            &mut total as *mut _ as *mut libc::c_void,
            &mut len,
            std::ptr::null_mut(),
            0,
        ) == 0;
        let ram = if got && total > 0 {
            format!("{:.1}%", info.ri_phys_footprint as f64 / total as f64 * 100.0)
        } else {
            "n/a".to_string()
        };

        (cpu, ram)
    }
}

/// The app's cache on disk: the preview clips, the thumbnails and the size
/// estimates it keeps between runs.
#[tauri::command]
pub fn cache_size() -> u64 {
    fn walk(p: &std::path::Path) -> u64 {
        let mut total = 0;
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.filter_map(|e| e.ok()) {
                let path = e.path();
                if path.is_dir() {
                    total += walk(&path);
                } else if let Ok(m) = e.metadata() {
                    total += m.len();
                }
            }
        }
        total
    }
    let mut total = 0;
    if let Some(c) = dirs_next::cache_dir() {
        total += walk(&c.join("format-reaper"));
    }
    total + walk(&std::env::temp_dir().join("format-reaper"))
}

/// Without this the page changes colour but the title bar above it keeps the
/// Mac's own appearance.
#[tauri::command]
pub fn set_window_theme(window: tauri::Window, theme: String) -> Result<(), String> {
    let t = if theme == "light" { tauri::Theme::Light } else { tauri::Theme::Dark };
    window.set_theme(Some(t)).map_err(|e| e.to_string())
}

// ─── Folders the user picked ────────────────────────────────────────────────

fn bookmarks_file(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("folders.json")
}

fn read_bookmarks(app: &AppHandle) -> BTreeMap<String, String> {
    std::fs::read(bookmarks_file(app))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write_bookmarks(app: &AppHandle, map: &BTreeMap<String, String>) {
    if let Ok(json) = serde_json::to_vec_pretty(map) {
        let _ = std::fs::write(bookmarks_file(app), json);
    }
}

fn make_bookmark(path: &str) -> Option<String> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let data = url
        .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
            NSURLBookmarkCreationOptions::WithSecurityScope,
            None,
            None,
        )
        .ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(data.to_vec()))
}

/// Called right after the user picks a folder (the output folder, a watched
/// folder): keeps a bookmark so the app can still reach it next time.
#[tauri::command]
pub fn remember_folder(app: AppHandle, path: String) -> Result<(), String> {
    let Some(mark) = make_bookmark(&path) else {
        return Err("Format Reaper could not keep access to that folder.".to_string());
    };
    let mut map = read_bookmarks(&app);
    map.insert(path, mark);
    write_bookmarks(&app, &map);
    Ok(())
}

/// At start-up: opens every folder the user picked before. Access stays open
/// while the app runs.
pub fn restore_folders(app: &AppHandle) {
    let mut map = read_bookmarks(app);
    let mut changed = false;
    for (path, mark) in map.clone() {
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(mark) else { continue };
        let data = NSData::with_bytes(&bytes);
        let mut stale = objc2::runtime::Bool::NO;
        let url = unsafe {
            NSURL::URLByResolvingBookmarkData_options_relativeToURL_bookmarkDataIsStale_error(
                &data,
                NSURLBookmarkResolutionOptions::WithSecurityScope,
                None,
                &mut stale,
            )
        };
        let Ok(url) = url else {
            // The folder is gone: forget it.
            map.remove(&path);
            changed = true;
            continue;
        };
        unsafe {
            url.startAccessingSecurityScopedResource();
        }
        if stale.as_bool() {
            if let Some(fresh) = make_bookmark(&path) {
                map.insert(path, fresh);
                changed = true;
            }
        }
    }
    if changed {
        write_bookmarks(app, &map);
    }
}
