import { defineConfig } from "@playwright/test";

export default defineConfig({
  name: "partial",
  testDir: "./e2e",
  testMatch: "**/*.spec.ts",
  testIgnore: "**/ignored.spec.ts",
  projects: [
    { name: "directory", testDir: "./other" },
    { name: "match", testMatch: "**/*.test.ts" },
    { name: "ignore", testIgnore: "**/unused.spec.ts" },
    ...makeProjects(),
  ],
});
