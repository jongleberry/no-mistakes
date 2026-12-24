import { defineConfig, devices as presets } from "@playwright/experimental-ct-react";
import * as playwright from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  use: { baseURL: "http://localhost:3000", testIdAttribute: "data-cy" },
  projects: [
    { name: "renamed", use: { ...presets["Desktop Chrome"] } },
    { name: "namespace", use: { ...playwright.devices["Desktop Chrome"] } },
    { name: "namespace-other", use: { ...playwright.selectors["Desktop Chrome"] } },
  ],
});
