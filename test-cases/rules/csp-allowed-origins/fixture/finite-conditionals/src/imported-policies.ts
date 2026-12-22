declare const isProd: boolean;
declare function buildPolicy(): string;

export const BLOCK_IMG_POLICY = "img-src 'none'";
export const ALLOW_ALL_POLICY =
  "default-src 'self'; connect-src https://allowed.example; img-src https://img.example";
export const COND_IMG_POLICY = isProd ? "img-src https://img.example" : "img-src 'none'";
export const COND_CLEAN_POLICY = isProd
  ? "default-src 'self'; connect-src https://allowed.example; img-src https://img.example"
  : "default-src 'self'; connect-src https://allowed.example https://extra.example; img-src https://img.example";
export const RUNTIME_POLICY = buildPolicy();
export let MUTABLE_POLICY = "img-src 'none'";
export const NOT_A_POLICY = "hello world";
