import { defineConfig } from "vitest/config";

const shared = { test: { retry: 2 } };
const config = shared;

export default defineConfig({ test: config.test });
