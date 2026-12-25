import { defineConfig } from "@playwright/test";

export default defineConfig(
  { retries: 2, workers: 1, fullyParallel: false },
  process.env.CI ? { retries: 0, workers: 4, fullyParallel: true } : {},
);
