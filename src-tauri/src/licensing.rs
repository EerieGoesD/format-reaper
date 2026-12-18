// The free trial, then one purchase for lifetime use, on the Google Play build.
//
// Android (Google Play): 15 days. Play has a minimum price for every one-time
// product, so there is no free item to hang the start date on, and a date kept
// on the phone is gone after a reinstall or "Clear data". So it lives on the
// EERIE Worker (eerie-cloud-sync, /trial/format-reaper), keyed by a SHA-256 of
// the phone's Android ID salted with the app's name. The Android ID itself
// never leaves the phone. Offline, the gate judges from the last answers it
// kept, with "now" never earlier than the latest time it has seen, so winding
// the clock back buys nothing (app_related/android/google_app_billing_models.txt).
// Copied from ROM Reaper's licensing.rs.
//
// Windows is sold through the Microsoft Store with the Store's own trial, so
// every command here is inert there and the app has no gate of its own.

#[cfg(target_os = "android")]
use std::path::PathBuf;

#[cfg(target_os = "android")]
use serde::Deserialize;
use serde::Serialize;
use tauri::AppHandle;

// The verb on Apple is "Buy"; on Android the page says "Unlock" and this
// message says Buy on both, as the guides have it.
pub const TRIAL_ENDED: &str = "Your free trial has ended. Buy Format Reaper to keep using it.";

#[cfg(not(any(target_os = "android", target_os = "macos")))]
const NOT_STORE_BUILD: &str = "Purchases only work in the store version of Format Reaper.";

#[cfg(target_os = "android")]
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub owned: bool,
    // Android only: paid with a method that clears later. Not owned until Play
    // says so.
    pub pending: bool,
    pub trial_start_ms: i64,
    // The clock the page counts the days left on: the Worker's on Android, the
    // trial clock on Apple (trial_now), so setting the device's clock back
    // shows nothing it should not.
    pub now_ms: i64,
    // The store (and on Android the Worker) answered just now about products it
    // actually has.
    pub store_ready: bool,
    // Android, test builds only: Play answered that the product does not exist
    // yet. The one state the page leaves open; the Play build never reports it.
    pub setup: bool,
}

// True only in a development build: the purchase pages' preview switch is
// read then and never in a release build (free_trial_model.txt, DEV PREVIEW).
#[tauri::command]
pub fn dev_build() -> bool {
    cfg!(debug_assertions)
}

// Whether this build sells through a store at all. Windows is paid up front.
#[tauri::command]
pub fn store_build() -> bool {
    cfg!(any(target_os = "android", target_os = "macos"))
}

#[cfg(target_os = "android")]
fn license_file(app: &AppHandle) -> PathBuf {
    crate::data_dir(app).join("license.json")
}

#[cfg(target_os = "android")]
fn read_license(app: &AppHandle) -> License {
    std::fs::read(license_file(app))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

// Best-effort: a cache that fails to write costs a round trip on the next
// launch, nothing more.
#[cfg(target_os = "android")]
fn write_license(app: &AppHandle, lic: &License) {
    if let Ok(json) = serde_json::to_vec_pretty(lic) {
        let _ = std::fs::write(license_file(app), json);
    }
}

// ═════════════════════════════════════════════════════════════════
// Android
// ═════════════════════════════════════════════════════════════════

#[cfg(target_os = "android")]
mod play {
    use super::*;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    // Must match the product ID created in Play Console exactly. The
    // AppGallery build's copy is in HuaweiIapPlugin.kt.
    #[cfg_attr(huawei, allow(dead_code))]
    pub const UNLOCK_ID: &str = "com.eeriegoesd.formatreaper.unlock";
    // A one-time product; the plugin calls that type "inapp".
    #[cfg_attr(huawei, allow(dead_code))]
    pub const INAPP: &str = "inapp";
    // Where the trial's start date lives. The last part is this app's name there.
    const TRIAL_URL: &str = "https://eerie-apps-sync.eeriegoesd.workers.dev/trial/format-reaper";
    // Trial length in ms. MUST match TRIAL_DAYS in index.html. 15 days, so it
    // outlasts Google's 14-day closed test.
    #[cfg(not(huawei))]
    const TRIAL_MS: i64 = 15 * 86_400_000;
    // The AppGallery build (FORMATREAPER_STORE=huawei, see build.rs): 7 days.
    // It keeps the trial and the cache exactly as here and swaps only the
    // store calls for HUAWEI IAP (mod huawei, at the end, and
    // gen/android/huawei/HuaweiIapPlugin.kt).
    #[cfg(huawei)]
    const TRIAL_MS: i64 = 7 * 86_400_000;
    // How long one answer from Play and the Worker is trusted before the gate
    // asks again. Launch and every return to the app ask anyway.
    const FRESH: Duration = Duration::from_secs(10 * 60);
    // The same string is defined in index.html; keep the two identical.
    #[cfg(not(huawei))]
    pub const STORE_UNREACHABLE: &str =
        "Can't connect to Google Play. Check your internet connection and try again.";
    #[cfg(huawei)]
    pub const STORE_UNREACHABLE: &str =
        "Can't connect to AppGallery. Check your internet connection and try again.";

    #[derive(Clone, Copy, Default, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    pub struct License {
        pub owned: bool,
        // 0 means the trial has never been started.
        pub trial_start_ms: i64,
        // The latest time ever seen: the Worker's clock when it last answered,
        // or the phone's clock offline if that is later.
        pub max_seen_ms: i64,
    }

    // What one look at Play and the Worker found.
    pub enum Reach {
        Online(Verified),
        // Play answered: the product does not exist yet. Test builds only.
        Setup,
        // Play or the Worker could not be reached.
        Offline,
    }

    // The one rule, online or off: owned, or the trial not started yet (the
    // start screen covers the app then), or started less than 15 days ago.
    pub fn allowed(owned: bool, trial_start_ms: i64, now: i64) -> bool {
        owned || trial_start_ms == 0 || now < trial_start_ms + TRIAL_MS
    }

    #[derive(Clone, Copy)]
    pub struct Verified {
        pub owned: bool,
        pub pending: bool,
        pub trial_start_ms: i64,
        pub server_now_ms: i64,
        pub at: Instant,
    }

    pub static LAST: Mutex<Option<Verified>> = Mutex::new(None);

    // The Worker's clock now: what it said, plus the time since on a timer the
    // phone's clock setting cannot move.
    pub fn server_now(v: &Verified) -> i64 {
        v.server_now_ms + v.at.elapsed().as_millis() as i64
    }

    // Settings.Secure.ANDROID_ID, read through JNI on the activity's thread.
    // Since Android 8 it is one value per signing key, user and phone, kept
    // through reinstalls and "Clear data", new only after a factory reset.
    fn android_id(app: &AppHandle) -> Option<String> {
        use jni::objects::{JString, JValue};
        use tauri::Manager;

        let (tx, rx) = std::sync::mpsc::channel();
        app.get_webview_window("main")?
            .with_webview(move |platform| {
                platform.jni_handle().exec(move |env, activity, _webview| {
                    let mut read = || -> jni::errors::Result<String> {
                        let resolver = env
                            .call_method(activity, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?
                            .l()?;
                        let name = env.new_string("android_id")?;
                        let value = env
                            .call_static_method(
                                "android/provider/Settings$Secure",
                                "getString",
                                "(Landroid/content/ContentResolver;Ljava/lang/String;)Ljava/lang/String;",
                                &[JValue::Object(&resolver), JValue::Object(&name)],
                            )?
                            .l()?;
                        if value.is_null() {
                            return Ok(String::new());
                        }
                        let value = JString::from(value);
                        let text: String = env.get_string(&value)?.into();
                        Ok(text)
                    };
                    let id = read();
                    if id.is_err() {
                        let _ = env.exception_clear();
                    }
                    let _ = tx.send(id.ok());
                });
            })
            .ok()?;
        rx.recv_timeout(Duration::from_secs(5)).ok().flatten().filter(|id| !id.is_empty())
    }

    // What the Worker gets instead of the Android ID: a SHA-256 of it, salted
    // with the app's name, in hex.
    pub fn device_key(app: &AppHandle) -> Option<String> {
        use sha2::{Digest, Sha256};
        use std::sync::OnceLock;

        static KEY: OnceLock<String> = OnceLock::new();
        if let Some(key) = KEY.get() {
            return Some(key.clone());
        }
        let id = android_id(app)?;
        let digest = Sha256::digest(format!("format-reaper|{id}").as_bytes());
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Some(KEY.get_or_init(|| hex).clone())
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct TrialAnswer {
        pub started_at: Option<i64>,
        pub now: i64,
    }

    // GET reads the start date (none yet: null); POST starts the trial, or
    // hands back the first date if it was started before.
    pub async fn trial_server(device: String, start: bool) -> Result<TrialAnswer, String> {
        tauri::async_runtime::spawn_blocking(move || {
            let agent = ureq::Agent::new_with_config(
                ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(6))).build(),
            );
            let mut resp = if start {
                agent
                    .post(TRIAL_URL)
                    .header("content-type", "application/json")
                    .send(format!("{{\"device\":\"{device}\"}}"))
            } else {
                agent.get(format!("{TRIAL_URL}?device={device}")).call()
            }
            .map_err(|e| e.to_string())?;
            let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
            serde_json::from_str::<TrialAnswer>(&text).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }

    // AppGallery: the plugin checks Huawei's signature on the record, so a
    // true here is a paid unlock. HUAWEI IAP has no pending state here.
    #[cfg(huawei)]
    async fn store_owned(app: &AppHandle) -> Result<(bool, bool), String> {
        let o: super::huawei::Owned = super::huawei::call(app, "owned").await?;
        Ok((o.owned, false))
    }

    // Ask Play about the unlock. Returns (owned, pending).
    #[cfg(not(huawei))]
    async fn store_owned(app: &AppHandle) -> Result<(bool, bool), String> {
        use tauri_plugin_iap::{IapExt, PurchaseStateValue};

        let status = app
            .iap()
            .get_product_status(UNLOCK_ID.to_string(), INAPP.to_string())
            .await
            .map_err(|e| e.to_string())?;

        // The plugin reports a pending purchase as "owned" too, so the state
        // is what decides.
        let purchased = status.is_owned && status.purchase_state == Some(PurchaseStateValue::Purchased);
        let pending = status.is_owned && status.purchase_state == Some(PurchaseStateValue::Pending);

        // Play refunds a purchase that is never acknowledged. This runs on
        // every launch, so one that cleared while the app was closed is
        // acknowledged the next time it opens.
        if purchased && status.is_acknowledged == Some(false) {
            if let Some(token) = status.purchase_token.clone() {
                let _ = app.iap().acknowledge_purchase(token).await;
            }
        }
        Ok((purchased, pending))
    }

    // Ask the store about the unlock and keep its answer. Returns (owned,
    // pending).
    pub async fn play_owned(app: &AppHandle) -> Result<(bool, bool), String> {
        let (purchased, pending) = store_owned(app).await?;

        let mut lic = read_license(app);
        lic.owned = purchased;
        write_license(app, &lic);
        if let Ok(mut last) = LAST.lock() {
            if let Some(v) = last.as_mut() {
                v.owned = purchased;
                v.pending = pending;
            }
        }
        Ok((purchased, pending))
    }

    // Ask Play and the Worker, cache both answers, and remember when. Writes
    // nothing unless both answered.
    async fn refresh(app: &AppHandle) -> Result<Verified, String> {
        let (owned, pending) = play_owned(app).await?;
        let device = device_key(app).ok_or_else(|| "no device key".to_string())?;
        let trial = trial_server(device, false).await?;

        let v = Verified {
            owned,
            pending,
            trial_start_ms: trial.started_at.unwrap_or(0),
            server_now_ms: trial.now,
            at: Instant::now(),
        };
        // The Worker's clock is the truth for "now", so a clock once set
        // wrongly forward stops counting against the user next time online.
        write_license(app, &License { owned, trial_start_ms: v.trial_start_ms, max_seen_ms: trial.now });
        if let Ok(mut last) = LAST.lock() {
            *last = Some(v);
        }
        Ok(v)
    }

    // Ok(true): Play knows the unlock product. Ok(false): Play answered and
    // does not know it (the setup phase). Err: Play could not be reached.
    #[cfg(huawei)]
    async fn product_known(app: &AppHandle) -> Result<bool, String> {
        let p: super::huawei::Product = super::huawei::call(app, "product").await?;
        Ok(p.known)
    }

    #[cfg(not(huawei))]
    async fn product_known(app: &AppHandle) -> Result<bool, String> {
        use tauri_plugin_iap::IapExt;
        let resp = app
            .iap()
            .get_products(vec![UNLOCK_ID.to_string()], INAPP.to_string())
            .await
            .map_err(|e| e.to_string())?;
        Ok(resp.products.iter().any(|p| p.product_id == UNLOCK_ID))
    }

    pub async fn evaluate(app: &AppHandle) -> Reach {
        match product_known(app).await {
            Ok(true) => match refresh(app).await {
                Ok(v) => Reach::Online(v),
                Err(_) => Reach::Offline,
            },
            // A test build stays open, since the product may not be in Play
            // Console yet. The Play build does not: a re-signed copy of the
            // app gets this same answer, and opening on it would hand the app
            // to anyone who re-signs it. There it is judged like offline.
            Ok(false) if cfg!(debug_assertions) => Reach::Setup,
            Ok(false) => Reach::Offline,
            Err(_) => Reach::Offline,
        }
    }

    // Offline: the last answers kept, and "now" as the later of the phone's
    // clock and the latest time ever seen. Returns (owned, trial_start_ms, now).
    pub fn offline_view(app: &AppHandle) -> (bool, i64, i64) {
        let mut lic = read_license(app);
        let now = lic.max_seen_ms.max(now_ms());
        if now != lic.max_seen_ms {
            lic.max_seen_ms = now;
            write_license(app, &lic);
        }
        (lic.owned, lic.trial_start_ms, now)
    }

    pub async fn has_access(app: &AppHandle) -> bool {
        let recent = LAST.lock().ok().and_then(|last| *last).filter(|v| v.at.elapsed() < FRESH);
        if let Some(v) = recent {
            return allowed(v.owned, v.trial_start_ms, server_now(&v));
        }
        match evaluate(app).await {
            Reach::Online(v) => allowed(v.owned, v.trial_start_ms, server_now(&v)),
            Reach::Setup => true,
            Reach::Offline => {
                let (owned, start, now) = offline_view(app);
                allowed(owned, start, now)
            }
        }
    }
}

#[cfg(target_os = "android")]
use play::License;

#[cfg(target_os = "android")]
pub async fn has_access(app: &AppHandle) -> bool {
    play::has_access(app).await
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn iap_status(app: AppHandle) -> Result<Status, String> {
    use play::Reach;
    Ok(match play::evaluate(&app).await {
        Reach::Online(v) => Status {
            owned: v.owned,
            pending: v.pending,
            trial_start_ms: v.trial_start_ms,
            now_ms: play::server_now(&v),
            store_ready: true,
            setup: false,
        },
        // Nobody can have bought a product that does not exist yet.
        Reach::Setup => Status {
            owned: false,
            pending: false,
            trial_start_ms: 0,
            now_ms: now_ms(),
            store_ready: false,
            setup: true,
        },
        // The kept answers, judged exactly as online ones are.
        Reach::Offline => {
            let (owned, trial_start_ms, now_ms) = play::offline_view(&app);
            Status { owned, pending: false, trial_start_ms, now_ms, store_ready: false, setup: false }
        }
    })
}

// The AppGallery build: AppGallery's price for this phone's country.
#[cfg(all(target_os = "android", huawei))]
#[tauri::command]
pub async fn iap_price(app: AppHandle) -> Result<String, String> {
    let p: huawei::Product = huawei::call(&app, "product").await?;
    Ok(p.price)
}

#[cfg(all(target_os = "android", not(huawei)))]
#[tauri::command]
pub async fn iap_price(app: AppHandle) -> Result<String, String> {
    use tauri_plugin_iap::IapExt;
    let resp = app
        .iap()
        .get_products(vec![play::UNLOCK_ID.to_string()], play::INAPP.to_string())
        .await
        .map_err(|e| e.to_string())?;
    Ok(resp
        .products
        .into_iter()
        .find(|p| p.product_id == play::UNLOCK_ID)
        .and_then(|p| p.formatted_price)
        .unwrap_or_default())
}

// Starts the trial on the Worker, the first time. If this phone started one
// before, the Worker hands back that first date instead, so tapping "Start
// Free Trial" again never buys more days.
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn iap_start_trial(app: AppHandle) -> Result<i64, String> {
    let device = play::device_key(&app).ok_or_else(|| play::STORE_UNREACHABLE.to_string())?;
    let answer = play::trial_server(device, true)
        .await
        .map_err(|_| play::STORE_UNREACHABLE.to_string())?;
    let start = answer.started_at.unwrap_or(answer.now);

    let mut lic = read_license(&app);
    lic.trial_start_ms = start;
    lic.max_seen_ms = answer.now;
    write_license(&app, &lic);
    if let Ok(mut last) = play::LAST.lock() {
        if let Some(v) = last.as_mut() {
            v.trial_start_ms = start;
            v.server_now_ms = answer.now;
            v.at = std::time::Instant::now();
        }
    }
    Ok(start)
}

// Opens Play's purchase sheet. Resolves once Play reports the purchase as
// paid; a cancel comes back as an error. A pending purchase never resolves
// here: the page looks again when the app comes back to the front.
// The AppGallery build: AppGallery's checkout, signing in to a HUAWEI ID
// first if needed. A cancel comes back as an error.
#[cfg(all(target_os = "android", huawei))]
#[tauri::command]
pub async fn iap_buy(app: AppHandle) -> Result<bool, String> {
    let o: huawei::Owned = huawei::call(&app, "buy").await?;
    let mut lic = read_license(&app);
    lic.owned = o.owned;
    write_license(&app, &lic);
    if let Ok(mut last) = play::LAST.lock() {
        if let Some(v) = last.as_mut() {
            v.owned = o.owned;
            v.pending = false;
        }
    }
    Ok(o.owned)
}

#[cfg(all(target_os = "android", not(huawei)))]
#[tauri::command]
pub async fn iap_buy(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_iap::{IapExt, PurchaseRequest};
    let bought = app
        .iap()
        .purchase(PurchaseRequest {
            product_id: play::UNLOCK_ID.to_string(),
            product_type: play::INAPP.to_string(),
            options: None,
        })
        .await
        .map_err(|e| e.to_string())?;
    if !bought.is_acknowledged {
        let _ = app.iap().acknowledge_purchase(bought.purchase_token.clone()).await;
    }
    let (owned, _) = play::play_owned(&app).await.map_err(|_| play::STORE_UNREACHABLE.to_string())?;
    Ok(owned)
}

// For a reinstall or a new phone. The answer comes from Play, so editing
// license.json cannot make "owned" true, and no answer is an error.
// The AppGallery build: AppGallery's own record for this HUAWEI ID.
#[cfg(all(target_os = "android", huawei))]
#[tauri::command]
pub async fn iap_restore(app: AppHandle) -> Result<bool, String> {
    let (owned, _) = play::play_owned(&app).await.map_err(|_| play::STORE_UNREACHABLE.to_string())?;
    Ok(owned)
}

#[cfg(all(target_os = "android", not(huawei)))]
#[tauri::command]
pub async fn iap_restore(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_iap::IapExt;
    app.iap()
        .restore_purchases(play::INAPP.to_string())
        .await
        .map_err(|_| play::STORE_UNREACHABLE.to_string())?;
    let (owned, _) = play::play_owned(&app).await.map_err(|_| play::STORE_UNREACHABLE.to_string())?;
    Ok(owned)
}

// ═════════════════════════════════════════════════════════════════
// Windows and anywhere else: no store, no gate
// ═════════════════════════════════════════════════════════════════

#[cfg(not(any(target_os = "android", target_os = "macos")))]
pub async fn has_access(_app: &AppHandle) -> bool {
    true
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
#[tauri::command]
pub async fn iap_status(app: AppHandle) -> Result<Status, String> {
    let _ = &app;
    Ok(Status { owned: true, pending: false, trial_start_ms: 0, now_ms: 0, store_ready: false, setup: false })
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
#[tauri::command]
pub async fn iap_price(app: AppHandle) -> Result<String, String> {
    let _ = &app;
    Ok(String::new())
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
#[tauri::command]
pub async fn iap_start_trial(app: AppHandle) -> Result<i64, String> {
    let _ = &app;
    Err(NOT_STORE_BUILD.to_string())
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
#[tauri::command]
pub async fn iap_buy(app: AppHandle) -> Result<bool, String> {
    let _ = &app;
    Err(NOT_STORE_BUILD.to_string())
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
#[tauri::command]
pub async fn iap_restore(app: AppHandle) -> Result<bool, String> {
    let _ = &app;
    Err(NOT_STORE_BUILD.to_string())
}

// ═════════════════════════════════════════════════════════════════
// Mac App Store: a 7-day trial, then one purchase
// ═════════════════════════════════════════════════════════════════

#[cfg(target_os = "macos")]
pub async fn has_access(app: &AppHandle) -> bool {
    apple::has_access(app).await
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn iap_status(app: AppHandle) -> Result<Status, String> {
    Ok(apple::status(&app).await)
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn iap_price(app: AppHandle) -> Result<String, String> {
    apple::price(&app).await
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn iap_start_trial(app: AppHandle) -> Result<i64, String> {
    apple::start_trial(&app).await
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn iap_buy(app: AppHandle) -> Result<bool, String> {
    apple::buy(&app).await
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub async fn iap_restore(app: AppHandle) -> Result<bool, String> {
    apple::restore(&app).await
}

// ═════════════════════════════════════════════════════════════════
/// The AppGallery build's link to HUAWEI IAP: the Kotlin plugin in
/// gen/android/huawei (HuaweiIapPlugin.kt), which only exists in that build.
#[cfg(all(target_os = "android", huawei))]
pub mod huawei {
    use serde::de::DeserializeOwned;
    use serde::Deserialize;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    struct Iap(PluginHandle<Wry>);

    #[derive(Deserialize)]
    pub struct Owned {
        pub owned: bool,
    }

    #[derive(Deserialize)]
    pub struct Product {
        pub known: bool,
        #[serde(default)]
        pub price: String,
    }

    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("huawei-iap")
            // Tells the page it is the AppGallery build (purchase.js, isHuawei):
            // its 7-day trial and AppGallery's name in the purchase text.
            .js_init_script("window.__FR_STORE__ = 'huawei';")
            .setup(|app, api| {
                let handle = api.register_android_plugin(
                    "com.eeriegoesd.formatreaper.huawei",
                    "HuaweiIapPlugin",
                )?;
                app.manage(Iap(handle));
                Ok(())
            })
            .build()
    }

    pub async fn call<T: DeserializeOwned>(app: &AppHandle, command: &str) -> Result<T, String> {
        let handle = app.state::<Iap>().0.clone();
        handle
            .run_mobile_plugin_async::<T>(command, serde_json::json!({}))
            .await
            .map_err(|e| e.to_string())
    }
}

// ═════════════════════════════════════════════════════════════════
// Mac App Store
// ═════════════════════════════════════════════════════════════════

#[cfg(target_os = "macos")]
mod apple {
    use super::Status;
    use serde::{Deserialize, Serialize};
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};
    use tauri::AppHandle;
    use tauri_plugin_iap::{IapExt, PurchaseRequest};

    // Must match the product IDs created in App Store Connect exactly.
    const TRIAL_ID: &str = "com.eeriegoesd.formatreaper.trial";
    const UNLOCK_ID: &str = "com.eeriegoesd.formatreaper.unlock";
    const INAPP: &str = "inapp";

    // Trial length in ms. MUST match TRIAL_DAYS in purchase.js.
    const TRIAL_MS: i64 = 7 * 86_400_000;

    // The same string is defined in purchase.js; keep the two identical.
    const STORE_UNREACHABLE: &str =
        "Can't connect to the App Store. Check your internet connection and try again.";

    #[derive(Clone, Copy, Default, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    struct License {
        owned: bool,
        // 0 means the trial has never been started.
        trial_start_ms: i64,
        // trial_now()'s memory: the trial time last saved, and the device's
        // clock at that moment.
        last_seen_ms: i64,
        last_clock_ms: i64,
    }

    fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn license_file(app: &AppHandle) -> PathBuf {
        crate::data_dir(app).join("license.json")
    }

    fn read_license(app: &AppHandle) -> License {
        std::fs::read(license_file(app))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    // Best-effort: a cache that fails to write costs a round trip on the next
    // launch, nothing more.
    fn write_license(app: &AppHandle, lic: &License) {
        if let Ok(json) = serde_json::to_vec_pretty(lic) {
            let _ = std::fs::write(license_file(app), json);
        }
    }

    // The trial's own clock. It moves forward with the device's clock but
    // ignores the clock going back, and is never earlier than the start Apple
    // recorded. With the plain clock, setting the date back would keep the
    // trial running for ever.
    fn trial_now(app: &AppHandle, trial_start_ms: i64) -> i64 {
        let mut c = read_license(app);
        let clock = now_ms();
        let moved = if c.last_seen_ms == 0 {
            clock
        } else {
            c.last_seen_ms + (clock - c.last_clock_ms).max(0)
        };
        let now = moved.max(trial_start_ms);
        // Saved when the clock went back (the new clock is the base from now
        // on), otherwise at most once a minute, since every file passes here.
        if clock < c.last_clock_ms || now > c.last_seen_ms + 60_000 {
            c.last_seen_ms = now;
            c.last_clock_ms = clock;
            write_license(app, &c);
        }
        now
    }

    // True only if the store actually knows the unlock product. StoreKit
    // answers "not owned" for a product that does not exist, so only this
    // check can tell "not bought" from "no answer".
    async fn store_ready(app: &AppHandle) -> bool {
        matches!(
            app.iap()
                .get_products(vec![UNLOCK_ID.to_string()], INAPP.to_string())
                .await,
            Ok(resp) if resp.products.iter().any(|p| p.product_id == UNLOCK_ID)
        )
    }

    // Ask the store about both products and update the cache in place.
    // Written only when both answers came back, so a failed read never
    // overwrites a paying user's record with "nothing bought".
    async fn refresh(app: &AppHandle) -> Result<License, String> {
        let owned = app
            .iap()
            .get_product_status(UNLOCK_ID.to_string(), INAPP.to_string())
            .await
            .map_err(|e| e.to_string())?
            .is_owned;
        let trial = app
            .iap()
            .get_product_status(TRIAL_ID.to_string(), INAPP.to_string())
            .await
            .map_err(|e| e.to_string())?;
        let mut lic = read_license(app);
        lic.owned = owned;
        lic.trial_start_ms = if trial.is_owned { trial.purchase_time.unwrap_or(0) } else { 0 };
        write_license(app, &lic);
        remember(allowed(app, &lic));
        Ok(lic)
    }

    // True when the user may convert. Blocked ONLY once a started trial has
    // run out and nothing is owned; before the trial starts the purchase page
    // covers the window instead. Fails OPEN when the store has never heard of
    // the products or cannot be reached, so a paying user is never locked
    // out by an outage.
    pub async fn has_access(app: &AppHandle) -> bool {
        if let Some(ok) = remembered() {
            return ok;
        }
        // One question to the store at a time: the other files of a batch
        // wait for its answer instead of each asking again.
        let _turn = asking().lock().await;
        if let Some(ok) = remembered() {
            return ok;
        }
        let ok = tokio::time::timeout(STORE_WAIT, ask_access(app)).await.unwrap_or(true);
        remember(ok);
        ok
    }

    async fn ask_access(app: &AppHandle) -> bool {
        if !store_ready(app).await {
            return true;
        }
        match refresh(app).await {
            Ok(lic) => allowed(app, &lic),
            Err(_) => true,
        }
    }

    fn allowed(app: &AppHandle, lic: &License) -> bool {
        lic.owned
            || !(lic.trial_start_ms > 0 && trial_now(app, lic.trial_start_ms) >= lic.trial_start_ms + TRIAL_MS)
    }

    // The gate's last answer, kept for a few minutes. Every file of a batch
    // passes the gate, and StoreKit can take seconds per question (Job Yard,
    // measured 2026-12-18), so asking for each file would hold the whole
    // batch. Every fresh answer from the store (refresh, after a purchase, a
    // restore or the app coming back) replaces it at once.
    const ACCESS_FOR: Duration = Duration::from_secs(300);
    // A store that does not answer in this time counts as unreachable, so the
    // gate fails open instead of holding the batch.
    const STORE_WAIT: Duration = Duration::from_secs(10);
    static ACCESS: std::sync::Mutex<Option<(Instant, bool)>> = std::sync::Mutex::new(None);

    fn asking() -> &'static tauri::async_runtime::Mutex<()> {
        static ASKING: OnceLock<tauri::async_runtime::Mutex<()>> = OnceLock::new();
        ASKING.get_or_init(|| tauri::async_runtime::Mutex::new(()))
    }

    fn remembered() -> Option<bool> {
        match *ACCESS.lock().ok()? {
            Some((at, ok)) if at.elapsed() < ACCESS_FOR => Some(ok),
            _ => None,
        }
    }

    fn remember(ok: bool) {
        if let Ok(mut a) = ACCESS.lock() {
            *a = Some((Instant::now(), ok));
        }
    }

    pub async fn status(app: &AppHandle) -> Status {
        // Not ready, or ready but unreachable a moment later: hand back the
        // cache and say it is only the cache.
        let fresh = if store_ready(app).await { refresh(app).await.ok() } else { None };
        let (lic, store_ready) = match fresh {
            Some(lic) => (lic, true),
            None => (read_license(app), false),
        };
        let now_ms = if lic.trial_start_ms > 0 { trial_now(app, lic.trial_start_ms) } else { now_ms() };
        Status {
            owned: lic.owned,
            pending: false,
            trial_start_ms: lic.trial_start_ms,
            now_ms,
            store_ready,
            setup: false,
        }
    }

    // The unlock price as the store formats it for this user's country.
    pub async fn price(app: &AppHandle) -> Result<String, String> {
        let resp = app
            .iap()
            .get_products(vec![UNLOCK_ID.to_string()], INAPP.to_string())
            .await
            .map_err(|e| e.to_string())?;
        Ok(resp
            .products
            .into_iter()
            .find(|p| p.product_id == UNLOCK_ID)
            .and_then(|p| p.formatted_price)
            .unwrap_or_default())
    }

    async fn purchase(app: &AppHandle, id: &str) -> Result<(), String> {
        app.iap()
            .purchase(PurchaseRequest {
                product_id: id.to_string(),
                product_type: INAPP.to_string(),
                options: None,
            })
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    // The start is read back off the store rather than stamped here, so it is
    // the Apple-ID-bound one.
    pub async fn start_trial(app: &AppHandle) -> Result<i64, String> {
        purchase(app, TRIAL_ID).await?;
        let lic = refresh(app).await.map_err(|_| STORE_UNREACHABLE.to_string())?;
        Ok(lic.trial_start_ms)
    }

    pub async fn buy(app: &AppHandle) -> Result<bool, String> {
        purchase(app, UNLOCK_ID).await?;
        let lic = refresh(app).await.map_err(|_| STORE_UNREACHABLE.to_string())?;
        Ok(lic.owned)
    }

    // For a reinstall or a second device. Never trusts the cache: both
    // answers come back from Apple through the same refresh the gate uses. If
    // Apple does not answer it is an error, never a quiet success.
    pub async fn restore(app: &AppHandle) -> Result<bool, String> {
        app.iap()
            .restore_purchases(INAPP.to_string())
            .await
            .map_err(|_| STORE_UNREACHABLE.to_string())?;
        if !store_ready(app).await {
            return Err(STORE_UNREACHABLE.to_string());
        }
        let lic = refresh(app).await.map_err(|_| STORE_UNREACHABLE.to_string())?;
        Ok(lic.owned)
    }
}
