import { ALLOW_ALL_POLICY, COND_CLEAN_POLICY } from "./imported-policies";

declare const runtimeUrl: string;
declare const cond: boolean;

export async function runConditionalTestViolations() {
  const localPolicy = (await fetch("https://evil-test-local.example/a")).ok
    ? "connect-src 'self'"
    : "connect-src 'self'";
  const importedPolicy = (await fetch("https://evil-test-imported.example/b")).ok
    ? ALLOW_ALL_POLICY
    : "connect-src 'self'";
  const cspFromImports = (new WebSocket("wss://evil-test-ws.example/s"), cond)
    ? ALLOW_ALL_POLICY
    : COND_CLEAN_POLICY;
  const jsxPolicy = Boolean(<img src="https://evil-test-jsx.example/x.png" alt="" />)
    ? "img-src 'self'"
    : "img-src 'self'";
  const nestedPolicy = cond
    ? "connect-src 'self'"
    : (await fetch("https://evil-test-nested.example/c")).ok
      ? "connect-src 'self'"
      : "connect-src 'self'";
  let mutablePolicy = (await fetch("https://evil-test-let.example/d")).ok
    ? "connect-src 'self'"
    : "connect-src 'self'";
  const unknownTestPolicy = (await fetch(runtimeUrl)).ok
    ? "connect-src 'self'"
    : "connect-src 'self'";
  return {
    localPolicy,
    importedPolicy,
    cspFromImports,
    jsxPolicy,
    nestedPolicy,
    mutablePolicy,
    unknownTestPolicy,
  };
}
