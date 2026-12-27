import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "e2e",
  testMatch: ["smoke/*.spec.ts", "skip/**/*.spec.ts", "./*.spec.ts"],
  testIgnore: "skip/*.spec.ts",
});
