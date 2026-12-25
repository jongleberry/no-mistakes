export const resize = () => new Worker(new URL('../workers/resize.worker.js', import.meta.url));
