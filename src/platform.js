// Runs before the page is drawn: marks the Google Play build so its own
// layout (android.css) is there from the first frame, and loads the desktop
// fonts only on the desktop (the phone uses its own, with no web request).
(function () {
  var android = /Android/i.test(navigator.userAgent);
  if (android) {
    document.documentElement.classList.add('android');
  } else {
    var link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = 'https://fonts.googleapis.com/css2?family=DM+Sans:ital,opsz,wght@0,9..40,300;0,9..40,400;0,9..40,500;0,9..40,600&family=JetBrains+Mono:wght@400;500&display=swap';
    document.head.appendChild(link);
  }
})();
