import { defineConfig } from "@playwright/test";

const config = { workers: 1, retries: 0 };
config.workers = 4;

export default defineConfig(config);
