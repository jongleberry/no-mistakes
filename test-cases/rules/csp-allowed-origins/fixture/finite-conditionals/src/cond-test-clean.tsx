import { ALLOW_ALL_POLICY, COND_CLEAN_POLICY } from "./imported-policies";

declare const cond: boolean;

export async function runConditionalTestClean() {
  const localPolicy = (await fetch("https://a.example/check")).ok
    ? "connect-src 'self'"
    : "connect-src 'self'";
  const importedPolicy = (await fetch("https://b.example/check")).ok
    ? ALLOW_ALL_POLICY
    : "connect-src 'self'";
  const cspFromImports = (await fetch("/api/health"), cond)
    ? ALLOW_ALL_POLICY
    : COND_CLEAN_POLICY;
  const nestedPolicy = cond
    ? "connect-src 'self'"
    : (await fetch("https://a.example/nested")).ok
      ? "connect-src 'self'"
      : "connect-src 'self'";
  let mutablePolicy = (await fetch("https://b.example/let")).ok
    ? "connect-src 'self'"
    : "connect-src 'self'";
  return { localPolicy, importedPolicy, cspFromImports, nestedPolicy, mutablePolicy };
}
