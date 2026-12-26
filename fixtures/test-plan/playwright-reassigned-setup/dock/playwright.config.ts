import { defineConfig } from "@playwright/test";

let base = { globalSetup: "./stale-spread.ts" };
base = { globalSetup: "./live-spread.ts" };

export default defineConfig({
  ...base,
  name: "dock",
  testDir: "./e2e",
});
