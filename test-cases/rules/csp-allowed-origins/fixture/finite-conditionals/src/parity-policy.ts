import { labelA, labelB, runtimeNonce } from "./runtime-imports";
import { API_HOST } from "./shared-hosts";

const host = location.hash ? "https://a.example" : "https://b.example";

export const unrelatedJoin = [labelA, labelB].join("-");
export const noncePolicy = `default-src 'self'; script-src 'nonce-${runtimeNonce}' https://a.example; connect-src https://a.example https://b.example`;
export const concatNoncePolicy = "script-src 'nonce-" + runtimeNonce + "' https://a.example";
export const arrayPolicies = [
  "default-src 'self'; script-src https://a.example; img-src https://a.example https://b.example; connect-src https://a.example https://b.example",
  `default-src 'self'; script-src https://a.example; img-src ${host}; connect-src https://a.example https://b.example`,
];
export const importedArrayPolicies = [
  "default-src 'self'; script-src https://a.example; img-src https://a.example https://b.example; connect-src https://a.example https://b.example",
  `default-src 'self'; script-src https://a.example; img-src ${API_HOST}; connect-src https://a.example https://b.example`,
];
