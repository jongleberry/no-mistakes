import merge from "deepmerge";

export function deep() {
  return merge({ a: 1 }, { b: 2 });
}
