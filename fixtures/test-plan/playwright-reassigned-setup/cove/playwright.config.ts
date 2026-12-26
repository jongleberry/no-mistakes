import { defineConfig } from "@playwright/test";

const activeSetup = "./active-setup.ts";
const shadowedSetup = "./shadowed-setup.ts";
function helper(shadowedSetup: string) {
  shadowedSetup = "./other.ts";
  return shadowedSetup;
}
void helper;

export default defineConfig({
  name: "cove",
  testDir: "./e2e",
  globalSetup: [activeSetup, shadowedSetup],
});
