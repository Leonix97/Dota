// Guarda la app para que abra sin internet. Siempre intenta la versión nueva primero.
const C = 'libreta-dota-v60';
const CORE = ['./', 'index.html', 'manifest.webmanifest', 'icon-mmr-192.png', 'icon-mmr-512.png', 'icon-mmr-maskable-512.png', 'apple-touch-icon-mmr.png'];
self.addEventListener('install', e => {
  e.waitUntil(caches.open(C).then(c => c.addAll(CORE)).then(() => self.skipWaiting()));
});
self.addEventListener('activate', e => {
  e.waitUntil(caches.keys().then(k => Promise.all(k.filter(x => x !== C).map(x => caches.delete(x)))).then(() => self.clients.claim()));
});
// La página, el manifiesto y version.json se piden siempre al servidor, sin la caché del navegador
const fresh = r => { const u = new URL(r.url); return u.origin === location.origin && (r.mode === 'navigate' || /(\/|\.html|\.json|\.webmanifest)$/.test(u.pathname)); };
self.addEventListener('fetch', e => {
  const r = e.request;
  if (r.method !== 'GET') return;
  e.respondWith(
    (fresh(r) ? fetch(r.url, { cache: 'no-cache', credentials: 'same-origin' }) : fetch(r)).then(res => { const cp = res.clone(); caches.open(C).then(c => c.put(r, cp)); return res; })
      .catch(() => caches.match(r).then(m => m || caches.match('index.html')))
  );
});
