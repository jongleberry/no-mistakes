import { defineConfig } from "@playwright/test";
export default defineConfig({
  testIgnore: "**/restored.spec.ts",
  projects: [{ name: "mobile", testDir: "e2e", testIgnore: [] }],
});
