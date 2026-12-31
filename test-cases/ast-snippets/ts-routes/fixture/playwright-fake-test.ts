export * as pwNamespace from "@playwright/test";
export * as localNs from "./pw-ns";
export function test(_name: string, fn: (args: { request: { get: (u: string) => Promise<void> } }) => Promise<void>) {
  return fn({ request: { get: async () => {} } });
}
