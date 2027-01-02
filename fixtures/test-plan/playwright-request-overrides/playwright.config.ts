import { defineConfig } from "@playwright/test";

export default defineConfig({
  name: "local",
  testDir: ".",
  testMatch: ["**/sibling/*.spec.ts", "**/ignored.spec.ts"],
  use: { baseURL: "http://localhost:3000" },
});
