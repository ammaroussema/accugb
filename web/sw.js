const CACHE_NAME = "accugb-web-v1";
const PRECACHE = [
    "./",
    "./index.html",
    "./styles.css",
    "./app.js",
    "./storage.js",
    "./gl-renderer.js",
    "./wav.js",
    "./audio-worklet.js",
    "./manifest.webmanifest",
    "./assets/accugb.png",
    "./assets/accugb.ico",
    "./fonts/Early Gameboy.ttf",
    "./pkg/accugb.js",
    "./pkg/accugb_bg.wasm",
];

self.addEventListener("install", (event) => {
    event.waitUntil(
        caches
            .open(CACHE_NAME)
            .then((cache) => cache.addAll(PRECACHE))
            .then(() => self.skipWaiting())
    );
});

self.addEventListener("activate", (event) => {
    event.waitUntil(
        caches
            .keys()
            .then((keys) =>
                Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
            )
            .then(() => self.clients.claim())
    );
});

self.addEventListener("fetch", (event) => {
    if (event.request.method !== "GET") {
        return;
    }
    const url = new URL(event.request.url);
    if (url.origin !== self.location.origin) {
        return;
    }
    event.respondWith(
        caches.open(CACHE_NAME).then(async (cache) => {
            const cached = await cache.match(event.request);
            const network = fetch(event.request)
                .then((response) => {
                    if (response && response.ok) {
                        cache.put(event.request, response.clone());
                    }
                    return response;
                })
                .catch(() => cached);
            return cached || network;
        })
    );
});
