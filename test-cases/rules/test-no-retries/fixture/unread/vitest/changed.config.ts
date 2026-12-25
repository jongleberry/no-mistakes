import { defineConfig } from "vitest/config";

const config = { test: { retry: 0 } };
if (process.env.CI) config.test.retry = 2;

export default defineConfig(config);
