// Orbe service worker — app-shell cache only.
//
// Design goals (SPEC §G "instant"): after the first load the shell boots from
// cache, and API traffic always goes to the network — a CRM must never show
// stale stock.
//
// Bump CACHE when the shell strategy changes; old caches are dropped on activate.

const CACHE = "orbe-shell-v2";
const SHELL = [
  "/",
  "/main.css",
  "/manifest.json",
  "/icon-192.svg",
  "/icon-512.svg",
  "/fonts/atkinson-hyperlegible-400.woff2",
  "/fonts/atkinson-hyperlegible-700.woff2",
];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches.open(CACHE).then((cache) => cache.addAll(SHELL)).then(() => self.skipWaiting())
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim())
  );
});

self.addEventListener("fetch", (event) => {
  const req = event.request;

  // Only GET leaves this worker alone-ish: never cache mutations or API reads.
  if (req.method !== "GET") return;

  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  if (url.pathname.startsWith("/api/")) return; // API is always live

  // Network-first for the shell so a deploy is never masked by a stale cache;
  // the cache is the offline fallback. Updated copies refresh the cache.
  event.respondWith(
    fetch(req)
      .then((res) => {
        if (res.ok && (url.pathname.startsWith("/wasm/") || /\\.(css|js|svg|json|woff2)$/.test(url.pathname))) {
          const copy = res.clone();
          caches.open(CACHE).then((cache) => cache.put(req, copy));
        }
        return res;
      })
      .catch(() => caches.match(req).then((hit) => hit || caches.match("/")))
  );
});
