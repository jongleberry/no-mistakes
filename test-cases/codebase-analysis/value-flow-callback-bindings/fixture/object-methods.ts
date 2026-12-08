const enqueue = () => {};
export const unrelated = {
  cb: () => enqueue(),
  unrelated() {},
};
export const matching = {
  cb: () => enqueue(),
  cb() {},
};

export const accessor = {
  cb: false,
  get cb() {
    return () => enqueue();
  },
  set cb(next) {},
};

declare const computedKey: string;
export const computedUnknown = {
  [computedKey]() {},
};
