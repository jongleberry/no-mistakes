import { defineConfig } from "@playwright/test";

let hook = "./stale-hook.ts";
hook = "./next-hook.ts";

export default defineConfig({
  name: "pier",
  testDir: "./e2e",
  globalSetup: hook,
});
