import {
  ALLOW_ALL_POLICY,
  COND_CLEAN_POLICY,
  NOT_A_POLICY,
  RUNTIME_POLICY,
} from "./imported-policies";

declare const isProd: boolean;
declare const runtimeVal: string;
declare const dynamicSep: string;

const condPolicy = isProd
  ? "connect-src 'self' https://allowed.example"
  : "connect-src 'self' https://allowed.example https://extra.example";
const otherCondPolicy = isProd
  ? "img-src 'self' https://img.example"
  : "img-src 'self' https://img.example https://extra.example";
const nonPolicyCond = isProd ? "alpha" : "beta";

export const validCondArray = [condPolicy, otherCondPolicy];
export const validLabeledArray = ["Content-Security-Policy", condPolicy];
export const validImportedArray = [ALLOW_ALL_POLICY, COND_CLEAN_POLICY];

export const ignoredNonPolicyCond = [nonPolicyCond, runtimeVal];
export const ignoredNotAPolicy = [NOT_A_POLICY, runtimeVal];
export const ignoredRuntimeImport = [RUNTIME_POLICY, runtimeVal];
export const ignoredNonPolicyJoin = [nonPolicyCond].join(dynamicSep);
