export const resize = () => new Worker(new URL('../../workers/resize.worker.ts', import.meta.url));
