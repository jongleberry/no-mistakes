import { defineConfig } from "@playwright/test";

export default defineConfig({
  name: "broken",
  testDir: "./broken",
  projects: makeProjects(),
});
