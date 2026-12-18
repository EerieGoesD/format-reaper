// Runs before the page is drawn: marks the Google Play build and the Mac App
// Store build so their own layouts (android.css, mac.css) are there from the
// first frame, and loads the web fonts only on Windows (the phone and the Mac
// use their own, with no web request).
(function () {
  var ua = navigator.userAgent;
  var android = /Android/i.test(ua);
  var mac = !android && /Macintosh/i.test(ua);
  if (android) {
    document.documentElement.classList.add('android');
  } else if (mac) {
    document.documentElement.classList.add('mac');
  } else {
    var link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = 'https://fonts.googleapis.com/css2?family=DM+Sans:ital,opsz,wght@0,9..40,300;0,9..40,400;0,9..40,500;0,9..40,600&family=JetBrains+Mono:wght@400;500&display=swap';
    document.head.appendChild(link);
  }
})();
