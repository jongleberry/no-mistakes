import { defineConfig } from "@playwright/test";

export default defineConfig({
  name: "invalid",
  testDir: "./e2e",
  projects: makeProjects(),
});
