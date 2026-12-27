import { test } from "@playwright/test";

const ci = Boolean(process.env.CI);
declare const opt: ((x: unknown) => unknown) | undefined;
let y: unknown;

if (ci) {
  opt?.(test.describe.configure({ mode: ci ? "parallel" : "serial" }));
  (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as { x?: unknown })?.x;
  (test.describe.configure({ mode: ci ? "parallel" : "serial" }) as unknown as unknown[])?.[0];
  y ??= test.describe.configure({ mode: ci ? "parallel" : "serial" });
}
