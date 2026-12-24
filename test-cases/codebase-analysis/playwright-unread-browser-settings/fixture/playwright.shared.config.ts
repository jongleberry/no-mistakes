import { defineConfig } from "@playwright/test";
import { sharedUse } from "./shared-use";

export default defineConfig({
  testDir: "./e2e/kept",
  use: { baseURL: "http://localhost:3000" },
  projects: [{ name: "chromium", use: { ...sharedUse } }],
});
