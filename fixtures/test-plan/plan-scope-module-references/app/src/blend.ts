export const blend = () => new Worker(new URL('~workers/blend.worker.js', import.meta.url));
