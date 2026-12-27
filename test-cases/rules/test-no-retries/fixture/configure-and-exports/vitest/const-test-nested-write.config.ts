import { defineConfig } from "vitest/config";

const config = { test: { retry: 2 } };
config.test.environment = "node";

export default defineConfig(config);
