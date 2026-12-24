import { defineConfig, devices } from "@playwright/test";
import { projects } from "./projects";

export default defineConfig({
  testDir: "./e2e",
  use: { baseURL: "http://localhost:3000", testIdAttribute: "data-cy", ...devices["Desktop Chrome"] },
  projects,
});
