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

/* =========================================================================
   THE MAC APP STORE VERSION: 7 days free, then one App Store purchase
   (app-related/apple/free_trial_model.txt and paywall_layout.txt). Two
   non-consumables: the $0 trial and the unlock. While the store has not
   answered, nothing is locked and the trial bar offers the purchase.
   ========================================================================= */
(function () {
  if (!IS_MAC) return;
  const byId = (id) => document.getElementById(id);
  const APP_NAME = 'Format Reaper';
  // MUST match TRIAL_MS in licensing.rs (mod apple).
  const TRIAL_DAYS = 7;
  const DAY_MS = 86400000;
  const STOPS = 'converting your files';
  // The same strings are in licensing.rs; keep them identical.
  const STORE_UNREACHABLE = "Can't connect to the App Store. Check your internet connection and try again.";
  const NOT_STORE_BUILD = 'Purchases only work in the App Store version of Format Reaper.';
  const TRIAL_ENDED = 'Your free trial has ended. Buy Format Reaper to keep using it.';
  const CANCEL_NOTE = 'Purchase canceled.';
  const NOTHING_FOUND = 'No purchase found for this Apple ID.';
  const START_LINE = 'Converts video, audio and pictures on your Mac.';
  const AFTER_THAT = 'Converting files stops until you buy ' + APP_NAME + '.';
  const BENEFITS = [
    'Video, audio and image conversion',
    'MP4, MP3, WebP, AVIF and more',
    'Shrink a video to fit a size',
    'Your files stay on your Mac',
  ];
  const MARK = '<svg width="46" height="46" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"/><path d="M10 9l5 3-5 3z" fill="currentColor"/><path d="M3 11h18"/></svg>';
  const CROSS = '<svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>';

  let storeBuild = false;
  let storeLive = false;
  let owned = false;
  let trialStartMs = 0;
  let clockAhead = 0;
  let unlockPrice = '';
  let licBusy = false;
  let licPreview = false;
  let screen = ''; // "", "start", "paywall" or "offer"

  const isUserCancel = (e) => /cancel/i.test(String(e || ''));
  function friendlyStoreError(e) {
    const s = String(e || '').replace(/^Error:\s*/, '');
    if ([STORE_UNREACHABLE, NOT_STORE_BUILD, TRIAL_ENDED].includes(s)) return s;
    if (/not ready|connect|network|unavailable|product not found|offline|internet/i.test(s)) return STORE_UNREACHABLE;
    return 'The purchase did not go through. Try again.';
  }
  const trialLeftMs = () => trialStartMs + TRIAL_DAYS * DAY_MS - (Date.now() + clockAhead);
  const el = (tag, cls, text) => {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text != null) n.textContent = text;
    return n;
  };
  const msgLine = () => document.querySelector('#buyPage .buy-msg');
  function note(line, words) {
    if (!line) return showAlert(words);
    line.textContent = words;
    line.classList.add('note');
  }
  function error(line, words) {
    if (!line) return showAlert(words);
    line.textContent = words;
    line.classList.remove('note');
  }

  // Owning it, or being inside the seven days, leaves the app open. Never
  // having started shows the start page; a trial that has run out shows the
  // paywall. The trial bar is the one place to buy while the app is open.
  function computeAccessAndUI() {
    const bar = byId('trialBar'), text = byId('trialText'), buy = byId('trialBuy');
    if (!storeBuild || owned) {
      bar.hidden = true;
      if (screen) closeBuyPage();
      return;
    }
    if (!storeLive) {
      if (screen && screen !== 'offer') closeBuyPage();
      text.textContent = APP_NAME + ' is a one-time purchase';
      buy.textContent = 'Buy ' + APP_NAME;
      buy.onclick = openOffer;
      bar.hidden = !!screen;
      return;
    }
    if (trialStartMs > 0) {
      const left = trialLeftMs();
      if (left > 0) {
        if (screen && screen !== 'offer') closeBuyPage();
        const days = Math.max(1, Math.ceil(left / DAY_MS));
        text.textContent = days === 1 ? '1 day left in your free trial' : days + ' days left in your free trial';
        buy.textContent = unlockPrice ? 'Buy for ' + unlockPrice : 'Buy';
        buy.onclick = () => buyUnlock(null);
        bar.hidden = !!screen;
        return;
      }
      bar.hidden = true;
      showBuyPage('paywall');
      return;
    }
    bar.hidden = true;
    showBuyPage('start');
  }

  function applyStatus(s) {
    storeLive = !!(s && s.storeReady);
    if (!storeLive) return;
    owned = !!s.owned;
    trialStartMs = Number(s.trialStartMs) || 0;
    clockAhead = Math.max(0, (Number(s.nowMs) || 0) - Date.now());
  }

  // Asks the store again. A thrown answer counts as no answer.
  async function refreshStore() {
    try { applyStatus(await invoke('iap_status')); } catch { storeLive = false; }
    if (storeLive || !unlockPrice) unlockPrice = (await invoke('iap_price').catch(() => '')) || unlockPrice;
  }

  function showBuyPage(kind) {
    const page = byId('buyPage');
    if (screen === kind && !page.hidden && kind !== 'offer') return;
    screen = kind;
    const price = unlockPrice;
    closeAlert();

    const icon = el('div', 'buy-icon');
    icon.setAttribute('aria-hidden', 'true');
    icon.innerHTML = MARK;
    const title = el('h2', 'buy-title', kind === 'start' ? APP_NAME : kind === 'paywall' ? 'Your free trial has ended' : 'Buy ' + APP_NAME);
    title.id = 'buyTitle';
    const line = el('p', 'buy-line', (kind === 'start' ? START_LINE : 'Buy ' + APP_NAME + ' to keep ' + STOPS + '.') + (price ? '' : ' You pay once.'));
    const benefits = el('ul', 'buy-benefits');
    BENEFITS.forEach((b) => benefits.appendChild(el('li', '', b)));

    let priceBox = null;
    if (price) {
      priceBox = el('div', 'buy-price');
      priceBox.append(el('span', 'buy-price-plan', 'Lifetime'), el('strong', '', price), el('span', 'buy-price-paid', 'Paid once. Not a subscription.'));
    }
    let steps = null;
    if (kind === 'start') {
      steps = el('ol', 'buy-steps');
      [
        ['Today', 'Every feature, free for ' + TRIAL_DAYS + ' days.'],
        ['Day ' + TRIAL_DAYS, 'The free trial ends. Nothing is charged.'],
        ['After that', AFTER_THAT],
      ].forEach(([head, words]) => {
        const li = el('li');
        li.append(el('strong', '', head), el('span', '', words));
        steps.appendChild(li);
      });
    }
    const main = el('button', 'buy-main', kind === 'start' ? 'Start Free Trial' : price ? 'Buy for ' + price : 'Buy ' + APP_NAME);
    main.type = 'button';
    main.disabled = licBusy;
    main.onclick = () => (kind === 'start' ? startTrial() : buyUnlock(msgLine));
    const small = kind === 'start' ? el('p', 'buy-small', 'Nothing is charged automatically.') : null;
    const restore = el('button', 'buy-restore', 'Restore Purchases');
    restore.type = 'button';
    restore.onclick = () => restoreUnlock(msgLine);
    const msg = el('p', 'buy-msg');
    msg.setAttribute('aria-live', 'polite');

    const left = el('div', 'buy-mac-left');
    left.append(icon, title, line, benefits);
    const right = el('div', 'buy-mac-right');
    right.append(...[priceBox, steps, main, small, restore, msg].filter(Boolean));
    const pair = el('div', 'buy-mac');
    pair.append(left, right);

    page.classList.add('mac');
    page.replaceChildren();
    if (kind === 'offer') {
      const close = el('button', 'buy-close');
      close.type = 'button';
      close.title = 'Not Now';
      close.setAttribute('aria-label', 'Not Now');
      close.innerHTML = CROSS;
      close.onclick = closeBuyPage;
      page.appendChild(close);
    }
    page.appendChild(pair);
    page.hidden = false;
    byId('trialBar').hidden = true;
  }

  function closeBuyPage() {
    const page = byId('buyPage');
    screen = '';
    page.hidden = true;
    page.replaceChildren();
    computeAccessAndUI();
  }

  // The trial bar's "Buy Format Reaper" while the store is silent: the page
  // as an offer, with a way out. It asks the store again first.
  async function openOffer() {
    showBuyPage('offer');
    if (licPreview) return;
    await refreshStore();
    if (screen === 'offer') showBuyPage('offer');
    computeAccessAndUI();
  }

  async function startTrial() {
    if (licBusy) return;
    licBusy = true;
    const line = msgLine();
    const btn = document.querySelector('#buyPage .buy-main');
    if (btn) btn.disabled = true;
    try {
      if (licPreview) trialStartMs = Date.now();
      else { await invoke('iap_start_trial'); await refreshStore(); }
      computeAccessAndUI();
    } catch (e) {
      if (isUserCancel(e)) note(line, CANCEL_NOTE);
      else error(line, friendlyStoreError(e));
    } finally {
      licBusy = false;
      if (btn && btn.isConnected) btn.disabled = false;
    }
  }

  async function buyUnlock(lineFn) {
    if (licBusy) return;
    licBusy = true;
    const line = lineFn ? lineFn() : null;
    const btn = lineFn ? document.querySelector('#buyPage .buy-main') : byId('trialBuy');
    if (btn) btn.disabled = true;
    try {
      if (licPreview) owned = true;
      else { await invoke('iap_buy'); await refreshStore(); }
      computeAccessAndUI();
    } catch (e) {
      if (isUserCancel(e)) note(line, CANCEL_NOTE);
      else error(line, friendlyStoreError(e));
    } finally {
      licBusy = false;
      if (btn && btn.isConnected) btn.disabled = false;
    }
  }

  // Settings passes no message line, so its answer comes in the alert.
  async function restoreUnlock(lineFn) {
    if (licBusy) return;
    licBusy = true;
    const line = lineFn ? lineFn() : null;
    try {
      if (!licPreview) {
        await invoke('iap_restore');
        const s = await invoke('iap_status');
        // Never read "owned" from the local copy: only a store answer counts.
        if (!s || !s.storeReady) { error(line, STORE_UNREACHABLE); return; }
        applyStatus(s);
      }
      // Redraw first: it may close the page the message would go on.
      computeAccessAndUI();
      const after = lineFn && screen ? msgLine() : null;
      note(after, owned ? 'Purchase restored.' : NOTHING_FOUND);
    } catch (e) {
      if (isUserCancel(e)) note(line, CANCEL_NOTE);
      else error(line, friendlyStoreError(e));
    } finally {
      licBusy = false;
    }
  }

  // Esc closes the offer; the start page and the paywall have no way out.
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && screen === 'offer' && byId('alertScrim').hidden) closeBuyPage();
  });
  byId('macRestore').onclick = () => restoreUnlock(null);

  // The preview switch, read only in a development build: localStorage
  // "fr_dev_license" = "start", "trial", "expired", "owned" or "silent",
  // with ":noprice" after it for the wording with no price, then reload.
  async function devPreviewFlag() {
    if (!(await invoke('dev_build').catch(() => false))) return '';
    try { return localStorage.getItem('fr_dev_license') || ''; } catch { return ''; }
  }

  async function initLicensing() {
    try { storeBuild = await invoke('store_build'); } catch {}
    if (!storeBuild) return;
    byId('macPurchase').hidden = false;
    const flag = await devPreviewFlag();
    if (flag) {
      const [mode, price] = flag.split(':');
      licPreview = true;
      storeLive = mode !== 'silent';
      unlockPrice = price === 'noprice' ? '' : '6,99 €';
      owned = mode === 'owned';
      trialStartMs = mode === 'trial' ? Date.now() - 2 * DAY_MS : mode === 'expired' ? Date.now() - 8 * DAY_MS : 0;
      computeAccessAndUI();
      return;
    }
    await refreshStore();
    computeAccessAndUI();
    // The page sees the trial end the moment it does, and a purchase made on
    // another Mac opens this one when the app comes back to the front.
    setInterval(computeAccessAndUI, 60000);
    document.addEventListener('visibilitychange', async () => {
      if (document.hidden || owned) return;
      await refreshStore();
      computeAccessAndUI();
    });
  }
  // A conversion refused because the trial ran out brings the page up.
  window.frLicenseCheck = async () => { if (!licPreview) await refreshStore(); computeAccessAndUI(); };
  initLicensing();
})();
