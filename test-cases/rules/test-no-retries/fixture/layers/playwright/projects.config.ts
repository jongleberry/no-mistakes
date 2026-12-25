import { defineConfig } from "@playwright/test";

export default defineConfig(
  {
    projects: [
      { name: "desktop", retries: 2, workers: 1 },
      { name: "phone", retries: 2 },
    ],
  },
  {
    projects: [
      { name: "desktop", retries: 0, workers: 4 },
      { name: "tablet", retries: 3 },
    ],
  },
);
