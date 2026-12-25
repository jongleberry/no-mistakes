import { defineConfig } from "@playwright/test";

export default process.env.CI
  ? defineConfig({ retries: 2, workers: 1 })
  : defineConfig({ retries: 0, workers: 4 });
