export const service = {
  run() { return 0; },
  run(a: boolean) { return a ? 1 : 0; },
  run(a: boolean, b: boolean) { return a && b ? 1 : 0; },
};
