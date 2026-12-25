import { defineConfig, mergeConfig } from "vitest/config";

const base = defineConfig({ test: { retry: 3 } });

export default defineConfig(({ mode }) => mergeConfig(base, { test: { retry: 0 } }));
