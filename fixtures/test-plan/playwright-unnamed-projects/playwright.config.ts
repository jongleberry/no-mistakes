import { defineConfig } from "@playwright/test";

function readMatchers() {
  return ["**/*.spec.ts"];
}

export default defineConfig({
  projects: [
    { testDir: "./dynamic", testMatch: readMatchers() },
    { testDir: "./static", testMatch: "**/*.spec.ts" },
  ],
});
