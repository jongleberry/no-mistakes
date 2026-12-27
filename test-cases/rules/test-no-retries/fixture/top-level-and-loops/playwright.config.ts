import { defineConfig } from "@playwright/test";
import { isCI } from "./env";

process.env.TZ = "UTC";

export default defineConfig({
  retries: isCI ? 2 : 0,
  workers: isCI ? 1 : undefined,
  projects: [
    { name: "env-write", retries: process.env.CI ? 2 : 0 },
    { name: "or-flag", retries: process.env.CI || process.env.BUILDKITE ? 2 : 0 },
  ],
});
