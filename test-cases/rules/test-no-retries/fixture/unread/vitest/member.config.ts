import { defineConfig } from "vitest/config";

const shared = { test: { retry: 0 } };

export default defineConfig({ test: shared.test });
