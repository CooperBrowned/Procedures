// If the app's own code fails to load, a service worker may be holding the wrong file for it
// (cached while a deploy changed the file names). Drop the service worker and its caches and
// reload, once per tab session. main.ts clears the flag once the app has started.
(function () {
  var KEY = 'procedures-recovered';
  function recover() {
    try {
      if (sessionStorage.getItem(KEY)) return;
      sessionStorage.setItem(KEY, '1');
    } catch (e) {
      return;
    }
    var jobs = [];
    if (navigator.serviceWorker) {
      jobs.push(navigator.serviceWorker.getRegistrations().then(function (rs) {
        return Promise.all(rs.map(function (r) { return r.unregister(); }));
      }));
    }
    if (window.caches) {
      jobs.push(caches.keys().then(function (ks) {
        return Promise.all(ks.map(function (k) { return caches.delete(k); }));
      }));
    }
    Promise.all(jobs).then(reload, reload);
  }
  function reload() {
    location.reload();
  }
  window.addEventListener(
    'error',
    function (e) {
      var t = e.target;
      if (t && (t.tagName === 'SCRIPT' || t.tagName === 'LINK') && /\/assets\//.test(t.src || t.href || '')) recover();
    },
    true,
  );
})();
