import { defineConfig } from "vitest/config";

const config = { test: { retry: 0 } };
config.test.environment = "node";

export default defineConfig(config);
