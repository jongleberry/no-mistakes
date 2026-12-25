import { defineConfig, devices } from "@playwright/test";
import { sharedUse } from "./shared-use";

export default defineConfig({
  testDir: "./e2e/kept",
  use: { ...sharedUse, baseURL: process.env.BASE_URL ?? "http://localhost:3000" },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
});
