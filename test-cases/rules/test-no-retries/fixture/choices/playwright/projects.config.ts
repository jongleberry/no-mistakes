import { defineConfig } from "@playwright/test";

export default defineConfig(
  {
    projects: [
      { name: "desktop", retries: 2, workers: 1 },
      { name: "phone", retries: 3 },
      { name: "tablet", retries: 4 },
    ],
  },
  {
    projects: [
      process.env.CI ? { name: "desktop", retries: 0, workers: 4 } : { name: "desktop" },
      process.env.CI ? { name: "phone", retries: 0 } : { name: "watch", retries: 5 },
      process.env.CI ? { name: "tablet", retries: 0 } : { name: "tablet", retries: 0, workers: 2 },
    ],
  },
);
