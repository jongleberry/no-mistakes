import { BLOCK_IMG_POLICY, COND_IMG_POLICY } from "./imported-policies";

declare const isProd: boolean;
declare const res: { setHeader(name: string, value: string): void };
declare const headers: { set(name: string, value: string): void };

res.setHeader("Content-Security-Policy", `${BLOCK_IMG_POLICY}`);
headers.set("Content-Security-Policy", "" + BLOCK_IMG_POLICY);
res.setHeader(
  "Content-Security-Policy",
  ["connect-src https://allowed.example", BLOCK_IMG_POLICY].join("; "),
);
export const cspConditional = isProd ? BLOCK_IMG_POLICY : COND_IMG_POLICY;
