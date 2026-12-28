// Service worker for the `serviceWorker.ready` check in web-apis.html.
self.addEventListener("install", event => {
  if (self.skipWaiting) event.waitUntil(self.skipWaiting());
});
