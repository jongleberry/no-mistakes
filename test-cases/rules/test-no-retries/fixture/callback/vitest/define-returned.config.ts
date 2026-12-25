import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => defineConfig({ test: { retry: 3 } }));
