// Registers the static-cache service worker. Optional: every PWA feature here is
// progressive, the app must keep working in browsers without service workers.
export function registerServiceWorker(): void {
	if (!import.meta.env.PROD || !('serviceWorker' in navigator)) return;

	const register = () => {
		navigator.serviceWorker.register('/sw.js').catch(() => {
			// Installability and caching are nice to have; never surface SDK errors.
		});
	};

	// Hydration can finish after the load event already fired, so don't rely on
	// 'load' alone.
	if (document.readyState === 'complete') register();
	else window.addEventListener('load', register, { once: true });
}
