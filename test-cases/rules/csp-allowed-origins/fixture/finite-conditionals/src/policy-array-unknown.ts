import { ALLOW_ALL_POLICY, NOT_A_POLICY, RUNTIME_POLICY } from "./imported-policies";
import { API_HOST } from "./shared-hosts";

declare const isProd: boolean;
declare const runtimePolicy: string;
declare const extraPolicies: string[];
declare const dynamicSep: string;
declare function buildExtraPolicy(): string;

const condPolicy = isProd
  ? "connect-src 'self' https://a.example https://b.example"
  : "connect-src 'self' https://a.example https://b.example https://c.example";
const singlePolicy = "connect-src 'self' https://a.example https://b.example";
const tplImportedPolicy = `connect-src 'self' https://a.example https://b.example; img-src ${API_HOST}`;

export const condWithRuntime = [condPolicy, runtimePolicy];
export const singleWithRuntime = [singlePolicy, runtimePolicy];
export const condWithSpread = [condPolicy, ...extraPolicies];
export const condWithElision = [condPolicy, ,];
export const condWithCall = [condPolicy, buildExtraPolicy()];
export const tplImportedWithRuntime = [tplImportedPolicy, runtimePolicy];
export const importedWithRuntime = [ALLOW_ALL_POLICY, runtimePolicy];
export const importedWithFailingImport = [ALLOW_ALL_POLICY, RUNTIME_POLICY];
export const importedWithNonPolicy = [ALLOW_ALL_POLICY, NOT_A_POLICY];

export const joinWithRuntime = [condPolicy, runtimePolicy].join("; ");
export const joinWithDynamicSep = [condPolicy].join(dynamicSep);
export const filteredJoin = [condPolicy].filter(Boolean).join("; ");
