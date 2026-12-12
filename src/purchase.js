/* =========================================================================
   THE FREE TRIAL AND THE PURCHASE (Google Play build only)
   15 days, then one Google Play purchase; the start date is kept on the
   EERIE Worker (app_related/android/google_app_billing_models.txt). Taken
   from ROM Reaper's Android version. The Windows build is a paid Store app
   and none of this runs there (store_build answers false).
   ========================================================================= */
(function () {
  if (!IS_ANDROID) return;
  const byId = (id) => document.getElementById(id);
  const APP_NAME = 'Format Reaper';
  // The AppGallery build (FORMATREAPER_STORE=huawei): licensing.rs's
  // huawei::init sets this before the page runs. 7 days and AppGallery's
  // names instead of Google Play's.
  const isHuawei = window.__FR_STORE__ === 'huawei';
  const STORE = isHuawei ? 'AppGallery' : 'Google Play';
  // MUST match TRIAL_MS in licensing.rs.
  const TRIAL_DAYS = isHuawei ? 7 : 15;
  const DAY_MS = 86400000;
  const STOPS = 'converting your files';
  // The same strings are in licensing.rs; keep them identical.
  const STORE_UNREACHABLE = "Can't connect to " + STORE + '. Check your internet connection and try again.';
  const NOT_STORE_BUILD = 'Purchases only work in the ' + STORE + ' version of Format Reaper.';
  const TRIAL_ENDED = 'Your free trial has ended. Buy Format Reaper to keep using it.';
  const CANCEL_NOTE = 'Purchase canceled.';
  const PENDING_TEXT = 'Your purchase is waiting for ' + STORE;
  const NOTHING_FOUND = isHuawei ? 'No purchase found for this HUAWEI ID.' : 'No purchase found for this Google account.';
  const BENEFITS = [
    'Video, audio and image conversion',
    'MP4, MP3, WebP, AVIF and more',
    'Shrink a video to fit a size',
    'Your files stay on your phone',
  ];
  const MARK = '<svg width="46" height="46" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M10 9l5 3-5 3z" fill="currentColor"/><path d="M3 11h18"/></svg>';

  let storeBuild = false;
  let owned = true;
  let pending = false;
  let trialStartMs = 0;
  let known = true;
  let setupPhase = false;
  let playAnswered = false;
  let clockOffset = 0;
  let unlockPrice = '';
  let licBusy = false;
  let offerOpen = false;
  let launchOfferShown = false;
  let card = ''; // "", "start", "paywall" or "offer"
  let licMsg = { text: '', note: false };

  const isUserCancel = (e) => /cancel/i.test(String(e || ''));

  function friendlyStoreError(e) {
    const s = String(e || '').replace(/^Error:\s*/, '');
    if ([STORE_UNREACHABLE, NOT_STORE_BUILD, TRIAL_ENDED].includes(s)) return s;
    if (/not ready|connect|network|unavailable|product not found|offline/i.test(s)) return STORE_UNREACHABLE;
    return 'The purchase did not go through. Try again.';
  }

  const trialEndsAt = () => trialStartMs + TRIAL_DAYS * DAY_MS;
  const trialNow = () => Date.now() + clockOffset;
  const daysLeft = () => Math.max(1, Math.ceil((trialEndsAt() - trialNow()) / DAY_MS));
  const daysLeftText = () => { const n = daysLeft(); return n + (n === 1 ? ' day' : ' days') + ' left in your free trial'; };
  const trialRunning = () => trialStartMs > 0 && trialNow() < trialEndsAt();
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

  function computeAccessAndUI() {
    const was = card;
    card = '';
    if (storeBuild && known && !owned && !setupPhase) {
      if (trialStartMs === 0) card = 'start';
      else if (trialNow() >= trialEndsAt()) card = 'paywall';
    }
    if (storeBuild && known && !owned && !card && offerOpen) card = 'offer';
    if (card !== 'offer') offerOpen = false;
    if (card !== was) licMsg = { text: '', note: false };
    renderBuyPage();
    renderPrefsBuy();
    if (pending && (card === 'paywall' || card === 'offer')) setLicMsg(PENDING_TEXT + '.', true);
    syncBack();
  }

  function setLicMsg(text, isNote) {
    licMsg = { text, note: !!isNote };
    const el = document.querySelector('#buyPage .buy-msg');
    if (el) {
      el.textContent = text;
      el.classList.toggle('note', !!isNote);
    }
  }

  let snackTimer = null;
  function snack(text) {
    clearTimeout(snackTimer);
    byId('snackText').textContent = text;
    byId('snack').hidden = false;
    snackTimer = setTimeout(() => { byId('snack').hidden = true; }, 3500);
  }

  // On the purchase page when one is up; otherwise a note at the bottom, or
  // the app's own error box for an error.
  function say(text, isNote) {
    if (card) setLicMsg(text, isNote);
    else if (isNote) snack(text);
    else toast(STORE, text, 'error', 6000);
  }

  function renderBuyPage() {
    const page = byId('buyPage');
    page.hidden = !card;
    if (!card) { page.innerHTML = ''; return; }
    const start = card === 'start';
    const offer = card === 'offer';
    const days = offer && trialRunning() ? daysLeft() : 0;
    const close = '<button class="buy-close" id="buyClose" title="Not Now" aria-label="Not Now">' +
      '<svg width="20" height="20" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg></button>';
    const icon = '<div class="buy-icon" aria-hidden="true">' + MARK + '</div>';
    const benefits = '<ul class="buy-benefits">' + BENEFITS.map((b) => '<li>' + esc(b) + '</li>').join('') + '</ul>';
    const title = start
      ? 'Try ' + APP_NAME + ' free for ' + TRIAL_DAYS + ' days'
      : card === 'paywall'
        ? 'Your free trial has ended'
        : days ? days + (days === 1 ? ' day' : ' days') + ' left in your free trial' : 'Buy ' + APP_NAME;
    const line = start
      ? 'Every feature included. No account, no card, no ads.'
      : card === 'paywall'
        ? 'Unlock ' + APP_NAME + ' to keep ' + STOPS + '.'
        : 'Unlock it now and keep ' + STOPS + ' for good.';
    const after = (unlockPrice ? unlockPrice + ' once' : 'One payment') + ' to keep ' + STOPS + '. Not a subscription.';
    const middle = start
      ? benefits +
        '<ol class="buy-steps">' +
        '<li><strong>Today</strong><span>Every feature, free.</span></li>' +
        '<li><strong>Day ' + TRIAL_DAYS + '</strong><span>The free trial ends. Nothing is charged.</span></li>' +
        '<li><strong>After that</strong><span>' + esc(after) + '</span></li></ol>'
      : benefits + (unlockPrice
        ? '<div class="buy-plan-row"><div class="buy-plan-words"><span class="buy-plan">Lifetime</span>' +
          '<span class="buy-plan-note">Pay once. Yours for good.</span></div><strong>' + esc(unlockPrice) + '</strong></div>'
        : '');
    const main = start ? 'Start Free Trial' : unlockPrice ? 'Unlock for ' + unlockPrice : 'Buy ' + APP_NAME;
    const small = start ? 'Nothing is charged automatically.' : 'One payment through ' + STORE + '. No subscription.';
    page.innerHTML =
      '<div class="buy-top' + (offer ? ' with-close' : '') + '">' + (offer ? close : '') + '</div>' +
      '<div class="buy-scroll"><div class="buy-col">' + icon +
      '<h2 class="buy-title">' + esc(title) + '</h2><p class="buy-line">' + esc(line) + '</p>' + middle + '</div></div>' +
      '<div class="buy-bottom"><div class="buy-col"><p class="buy-msg" aria-live="polite"></p>' +
      '<button class="buy-main" id="buyMain">' + esc(main) + '</button>' +
      '<p class="buy-small">' + esc(small) + '</p>' +
      '<button class="buy-restore" id="buyRestore">Restore Purchases</button></div></div>';
    byId('buyMain').disabled = licBusy;
    byId('buyRestore').disabled = licBusy;
    byId('buyMain').onclick = () => (start ? startTrial() : buyUnlock());
    byId('buyRestore').onclick = () => restoreUnlock();
    if (byId('buyClose')) byId('buyClose').onclick = closeOffer;
    setLicMsg(licMsg.text, licMsg.note);
  }

  // Settings: until the app is bought, a card saying where the trial stands
  // and the Buy button. Restore Purchases is a row of its own in every state.
  function renderPrefsBuy() {
    const box = byId('prefsBuy');
    const show = storeBuild && known && !owned;
    box.hidden = !show;
    byId('prefsPurchase').hidden = !storeBuild;
    if (!show) return;
    let text = APP_NAME + ' is a one-time purchase';
    if (pending) text = PENDING_TEXT;
    else if (!setupPhase && trialRunning()) text = daysLeftText();
    byId('prefsBuyText').textContent = text;
    byId('prefsBuyBtn').disabled = licBusy;
  }

  async function refreshLicense() {
    if (!storeBuild) return;
    try {
      const s = await invoke('iap_status');
      playAnswered = !!s.storeReady || !!s.setup;
      setupPhase = !!s.setup;
      owned = !setupPhase && !!s.owned;
      pending = !!s.pending;
      trialStartMs = s.trialStartMs || 0;
      if (s.nowMs) clockOffset = s.nowMs - Date.now();
      known = true;
      if (s.storeReady && !unlockPrice) unlockPrice = await invoke('iap_price').catch(() => '');
    } catch {}
    // Once per launch, the first time the answer is in: the buy popup.
    if (known && !launchOfferShown) {
      launchOfferShown = true;
      if (!owned) offerOpen = true;
    }
    computeAccessAndUI();
  }

  async function startTrial() {
    if (licBusy) return;
    licBusy = true;
    computeAccessAndUI();
    let err = '';
    let cancel = false;
    try {
      trialStartMs = await invoke('iap_start_trial');
    } catch (e) {
      cancel = isUserCancel(e);
      err = cancel ? CANCEL_NOTE : friendlyStoreError(e);
    }
    licBusy = false;
    launchOfferShown = true;
    offerOpen = false;
    computeAccessAndUI();
    if (err) say(err, cancel);
  }

  async function buyUnlock() {
    if (licBusy) return;
    licBusy = true;
    computeAccessAndUI();
    let msg = null;
    try {
      owned = await invoke('iap_buy');
    } catch (e) {
      msg = isUserCancel(e) ? [CANCEL_NOTE, true] : [friendlyStoreError(e), false];
    }
    licBusy = false;
    computeAccessAndUI();
    if (msg) say(msg[0], msg[1]);
  }

  async function restoreUnlock() {
    if (licBusy) return;
    licBusy = true;
    computeAccessAndUI();
    let msg;
    try {
      const found = await invoke('iap_restore');
      if (found) owned = true;
      await refreshLicense();
      msg = found ? ['Purchase restored.', true] : [NOTHING_FOUND, true];
    } catch (e) {
      msg = isUserCancel(e) ? [CANCEL_NOTE, true] : [STORE_UNREACHABLE, false];
    }
    licBusy = false;
    computeAccessAndUI();
    say(msg[0], msg[1]);
  }

  function closeOffer() {
    offerOpen = false;
    computeAccessAndUI();
  }

  // Back closes the buy popup. It is registered only while the popup is up;
  // the rest of the time Back is Android's own. The start page and the ended
  // trial have no way out by design.
  let backListener = null;
  function syncBack() {
    const app = window.__TAURI__ && window.__TAURI__.app;
    if (!app || !app.onBackButtonPress) return;
    const open = card === 'offer';
    if (open && !backListener) {
      backListener = app.onBackButtonPress(closeOffer).catch(() => null);
    } else if (!open && backListener) {
      const l = backListener;
      backListener = null;
      l.then((x) => x && x.unregister()).catch(() => {});
    }
  }

  byId('prefsBuyBtn').onclick = () => { offerOpen = true; buyUnlock(); };
  byId('prefsRestore').onclick = () => restoreUnlock();
  byId('prefsIssue').onclick = () => openUrl('https://github.com/EerieGoesD/format-reaper/issues/new?template=bug-report.md');
  byId('prefsSuggest').onclick = () => openUrl('https://github.com/EerieGoesD/format-reaper/issues/new?template=suggest-feature.md');
  byId('prefsCoffee').onclick = () => openUrl('https://buymeacoffee.com/eeriegoesd');
  byId('prefsPrivacy').onclick = () => openUrl('https://eeriegoesd.com/privacy-policy/format-reaper/');
  byId('prefsTerms').onclick = () => openUrl('https://eeriegoesd.com/terms/format-reaper/');
  byId('prefsContact').hidden = !isHuawei;
  byId('prefsContact').onclick = () => openUrl('mailto:eeriegoesd@gmail.com');

  async function initLicensing() {
    try { storeBuild = await invoke('store_build'); } catch {}
    if (!storeBuild) { computeAccessAndUI(); return; }
    owned = false;
    known = false;
    computeAccessAndUI();
    // Play's connection opens a moment after launch, so an early "no
    // answer" is tried again.
    for (const wait of [0, 2000, 6000]) {
      if (wait) await new Promise((r) => setTimeout(r, wait));
      await refreshLicense();
      if (playAnswered) break;
    }
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState !== 'visible') return;
      licBusy = false;
      refreshLicense();
    });
    setInterval(() => {
      if (!owned && !setupPhase && trialStartMs) computeAccessAndUI();
    }, 60000);
  }
  initLicensing();
})();
