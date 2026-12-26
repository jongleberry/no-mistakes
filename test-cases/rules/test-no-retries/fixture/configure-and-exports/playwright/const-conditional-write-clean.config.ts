import { defineConfig } from "@playwright/test";

const config = { workers: 4, retries: 0 };
if (process.env.CI) {
  config.workers = 4;
}

export default defineConfig(config);
