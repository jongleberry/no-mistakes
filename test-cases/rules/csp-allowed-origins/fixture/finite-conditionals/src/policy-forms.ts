import { IMPORTED_POLICY } from "./edge-hosts";

const host = location.hash ? "https://a.example" : "https://b.example";

export const pConcat = "connect-src https://a.example https://b.example; img-src " + host;
export const pJoin = ["connect-src https://a.example https://b.example", `img-src ${host}`].join(
  "; ",
);
export const pArray = ["connect-src https://a.example https://b.example", `img-src ${host}`];
export const pCond = location.hash
  ? "connect-src https://a.example https://b.example"
  : "connect-src https://a.example https://b.example";
export const pDeferredCond = location.hash
  ? "connect-src https://a.example https://b.example"
  : IMPORTED_POLICY;
