import { defineConfig, mergeConfig } from "vitest/config";

const base = defineConfig({ test: { retry: 0 } });

export default defineConfig(({ mode }) => mergeConfig(base, { test: { retry: 3 } }));
