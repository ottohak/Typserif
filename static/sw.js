// Typserif service worker.
//
// Scope: it only exists so the app is installable in Chromium browsers and so
// the immutable build assets can be cached. It deliberately does NOT touch
// navigations, the API, uploads, WebSockets (/yjs, /lsp) or the /pdf and /image
// endpoints - those are live server data and must never be served from a cache.
//
// HTML is never cached: index.html embeds the CSP hashes for the current build,
// so a stale copy would block the new bundle. Hashed assets under /_app/immutable
// keep their name forever, which makes cache-first safe.

const CACHE = 'typserif-assets-v1';
const CACHEABLE_PREFIXES = ['/_app/immutable/', '/excalidraw/', '/icons/'];

self.addEventListener('install', () => {
	self.skipWaiting();
});

self.addEventListener('activate', (event) => {
	event.waitUntil(
		(async () => {
			const keys = await caches.keys();
			await Promise.all(
				keys.filter((key) => key.startsWith('typserif-') && key !== CACHE).map((key) => caches.delete(key))
			);
			await self.clients.claim();
		})()
	);
});

self.addEventListener('fetch', (event) => {
	const request = event.request;
	if (request.method !== 'GET') return;

	const url = new URL(request.url);
	if (url.origin !== self.location.origin) return;
	if (!CACHEABLE_PREFIXES.some((prefix) => url.pathname.startsWith(prefix))) return;

	event.respondWith(
		(async () => {
			const cache = await caches.open(CACHE);
			const cached = await cache.match(request);
			if (cached) return cached;

			const response = await fetch(request);
			if (response.ok && response.type === 'basic') {
				cache.put(request, response.clone());
			}
			return response;
		})()
	);
});
