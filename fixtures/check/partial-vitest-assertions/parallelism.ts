// no-mistakes-disable-file vitest-project-policy: parallelism varies by environment
export const fileParallelism = process.env.PARALLEL === 'true';
