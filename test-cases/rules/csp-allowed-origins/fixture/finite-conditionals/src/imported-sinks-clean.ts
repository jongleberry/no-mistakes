import {
  ALLOW_ALL_POLICY,
  COND_CLEAN_POLICY,
  NOT_A_POLICY,
  RUNTIME_POLICY,
} from "./imported-policies";

declare const isProd: boolean;
declare const res: { setHeader(name: string, value: string | string[]): void };
declare const headers: {
  set(name: string, value: string): void;
  append(name: string, value: string): void;
};

res.setHeader("Content-Security-Policy", ALLOW_ALL_POLICY);
headers.set("Content-Security-Policy", COND_CLEAN_POLICY);
headers.append("Content-Security-Policy", `${ALLOW_ALL_POLICY}`);
res.setHeader("Content-Security-Policy", "" + ALLOW_ALL_POLICY);
res.setHeader("Content-Security-Policy", [ALLOW_ALL_POLICY, COND_CLEAN_POLICY]);
res.setHeader("Content-Security-Policy", [ALLOW_ALL_POLICY, COND_CLEAN_POLICY].join("; "));

export const headerObjDirect = { "Content-Security-Policy": ALLOW_ALL_POLICY };
export const headerObjKeyValue = {
  key: "Content-Security-Policy",
  value: COND_CLEAN_POLICY,
};
export const headerObjArray = {
  name: "Content-Security-Policy",
  value: [ALLOW_ALL_POLICY, COND_CLEAN_POLICY],
};
export const barePolicyArray = [
  "connect-src https://allowed.example",
  ALLOW_ALL_POLICY,
  `${COND_CLEAN_POLICY}`,
  "" + ALLOW_ALL_POLICY,
];
export const cspFromConditional = isProd ? ALLOW_ALL_POLICY : COND_CLEAN_POLICY;

// Non-CSP array and join with runtime/non-CSP imports must stay ignored.
export const unrelatedArray = ["plain", RUNTIME_POLICY, NOT_A_POLICY];
export const unrelatedJoin = [RUNTIME_POLICY, NOT_A_POLICY].join("; ");
