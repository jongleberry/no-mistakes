import { defineConfig } from "@playwright/test";

export default defineConfig({
  projects: process.env.CI ? [{ name: "desktop", retries: 2, workers: 1 }] : [],
});
