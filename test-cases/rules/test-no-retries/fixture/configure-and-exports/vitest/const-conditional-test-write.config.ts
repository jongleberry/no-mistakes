import { defineConfig } from "vitest/config";

const config = { test: { retry: 2 } };
if (process.env.CI) {
  config.test = { retry: 0 };
}

export default defineConfig(config);
