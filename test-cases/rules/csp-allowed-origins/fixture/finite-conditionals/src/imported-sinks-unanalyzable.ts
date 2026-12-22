import {
  MUTABLE_POLICY,
  NOT_A_POLICY,
  RUNTIME_POLICY,
} from "./imported-policies";
import { MISSING_POLICY } from "./does-not-exist";

declare const isProd: boolean;
declare const res: { setHeader(name: string, value: string | string[]): void };
declare const headers: { set(name: string, value: string): void };

// setHeader & variants
res.setHeader("Content-Security-Policy", RUNTIME_POLICY);
headers.set("Content-Security-Policy", MISSING_POLICY);
res.setHeader("Content-Security-Policy", MUTABLE_POLICY);
res.setHeader("Content-Security-Policy", NOT_A_POLICY);

// Header objects
export const objRuntime = { "Content-Security-Policy": RUNTIME_POLICY };
export const objMissing = { key: "Content-Security-Policy", value: MISSING_POLICY };
export const objMutable = { name: "Content-Security-Policy", value: MUTABLE_POLICY };

// Header arrays
res.setHeader("Content-Security-Policy", ["default-src 'self'", RUNTIME_POLICY]);
export const objArrayMissing = {
  key: "Content-Security-Policy",
  value: ["default-src 'self'", MISSING_POLICY],
};

// Bare policy arrays (identifier, template, and + around import)
export const bareRuntime = ["connect-src https://allowed.example", RUNTIME_POLICY];
export const bareTemplate = ["connect-src https://allowed.example", `${MISSING_POLICY}`];
export const bareAdd = ["connect-src https://allowed.example", "" + MUTABLE_POLICY];

// Templates, +, and join in header sinks
res.setHeader("Content-Security-Policy", `${RUNTIME_POLICY}`);
res.setHeader("Content-Security-Policy", "" + MISSING_POLICY);
res.setHeader("Content-Security-Policy", [RUNTIME_POLICY, MUTABLE_POLICY].join("; "));

// try_collect_const_conditional
export const cspCondRuntime = isProd ? "default-src 'self'" : RUNTIME_POLICY;
export const cspCondMissing = isProd ? MISSING_POLICY : MUTABLE_POLICY;
