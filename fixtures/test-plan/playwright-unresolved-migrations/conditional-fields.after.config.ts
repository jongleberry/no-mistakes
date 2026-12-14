import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "browser",
  projects: [
    {
      name: "browser",
      testDir: "browser",
      use: { baseURL: process.env.CI ? "http://127.0.0.1:3000" : "http://127.0.0.1:3001" },
    },
  ],
});
