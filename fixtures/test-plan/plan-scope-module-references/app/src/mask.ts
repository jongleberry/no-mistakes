export const mask = () => new Worker(new URL('~workers/mask.worker.ts', import.meta.url));
