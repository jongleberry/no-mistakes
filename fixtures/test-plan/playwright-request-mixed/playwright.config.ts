import { defineConfig } from "@playwright/test";

export default defineConfig({
  name: "local",
  testDir: "./readable",
  use: { baseURL: "http://localhost:3000" },
});
