export const project = {
  test: {
    // no-mistakes-disable-next-line vitest-project-policy: this project must run serially
    fileParallelism: false,
    maxWorkers: 1,
  },
};
