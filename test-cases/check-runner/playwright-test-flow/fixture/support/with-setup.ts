import type { test } from "@playwright/test";

export function withSetup(base: typeof test) {
  return base.extend({});
}
