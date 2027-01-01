import { defineConfig } from "@playwright/test";

export default defineConfig({
  name: "local",
  testDir: "./e2e",
  use: { baseURL: "http://localhost:3000" },
});
