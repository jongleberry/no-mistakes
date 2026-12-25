import { defineConfig, mergeConfig } from "vitest/config";

const base = defineConfig({ test: { retry: 2 } });

export default mergeConfig(base, defineConfig({ test: { retry: 0 } }));
