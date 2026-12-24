// Bundled from resize.worker.ts, so it does not import pixels.ts.
self.onmessage = (event) => self.postMessage(event.data / 2);
