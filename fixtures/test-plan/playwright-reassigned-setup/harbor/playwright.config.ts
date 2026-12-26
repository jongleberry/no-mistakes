import { defineConfig } from "@playwright/test";

let setupPath = "./stale-setup.ts";
setupPath = "./final-setup.ts";

let teardownPath = "./stale-teardown.ts";
teardownPath = "./final-teardown.ts";

const activeSetup = "./active-setup.ts";

export default defineConfig({
  name: "harbor",
  testDir: "./e2e",
  globalSetup: [setupPath, activeSetup],
  globalTeardown: teardownPath,
});
