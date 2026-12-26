import { defineConfig } from "@playwright/test";

const config = { workers: 1, retries: 2 };
if (process.env.CI) {
  config.workers = 4;
}
process.env.CI && (config.retries = 0);

export default defineConfig(config);
