import { BLOCK_IMG_POLICY, COND_IMG_POLICY } from "./imported-policies";

export const directObj = {
  "Content-Security-Policy": "connect-src https://allowed.example",
};
export const keyValueObj = {
  key: "Content-Security-Policy",
  value: BLOCK_IMG_POLICY,
};
export const condObj = {
  name: "Content-Security-Policy",
  value: COND_IMG_POLICY,
};
