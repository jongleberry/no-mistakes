import { defineConfig } from "@playwright/test";

let setupPath = "./stale-setup.ts";
setupPath = "./final-setup.ts";

let teardownPath = "./stale-teardown.ts";
teardownPath = "./final-teardown.ts";

const activeSetup = "./active-setup.ts";
const shadowedSetup = "./shadowed-setup.ts";
function helper(shadowedSetup: string) {
  shadowedSetup = "./other.ts";
  return shadowedSetup;
}
void helper;

export default defineConfig({
  name: "harbor",
  testDir: "./e2e",
  globalSetup: [setupPath, activeSetup, shadowedSetup],
  globalTeardown: teardownPath,
});
