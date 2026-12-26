import { defineConfig } from "@playwright/test";

let overrides = {};
if (process.env.CI) {
  overrides = { globalSetup: "../shared/ext-spread-ci.ts" };
}

export default defineConfig({
  testDir: "./e2e",
  globalSetup: "../shared/ext-spread-base.ts",
  ...overrides,
  name: "spread-nest",
});
