// The build emits the `.js` file from `crop.worker.ts`.
const script = new URL('../../workers/crop.worker.js', import.meta.url);

export const crop = () => navigator.serviceWorker.register(script);
