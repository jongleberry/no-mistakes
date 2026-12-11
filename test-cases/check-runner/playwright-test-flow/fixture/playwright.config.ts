import { defineConfig } from "@playwright/test";

export default defineConfig({
  projects: [
    { name: "browser", testDir: "./e2e" },
    { name: "other", testDir: "./other" },
    { name: "missing", testDir: "./missing-directory" },
  ],
});
