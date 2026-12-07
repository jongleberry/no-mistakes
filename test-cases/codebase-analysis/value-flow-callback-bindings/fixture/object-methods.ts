const enqueue = () => {};
export const unrelated = {
  cb: () => enqueue(),
  unrelated() {},
};
export const matching = {
  cb: () => enqueue(),
  cb() {},
};
