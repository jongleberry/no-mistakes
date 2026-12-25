import { defineConfig } from "@playwright/test";

export default process.env.CI
  ? defineConfig({ retries: 0, workers: 4 })
  : defineConfig({ workers: 8 });
