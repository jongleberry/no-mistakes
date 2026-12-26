import { defineConfig } from "@playwright/test";

let hook = "../shared/ext-setup.ts";
if (process.env.CI) {
  hook = "../shared/ext-setup-ci.ts";
}

export default defineConfig({
  name: "nest",
  testDir: "./e2e",
  globalSetup: hook,
});
