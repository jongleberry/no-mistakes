import { defineConfig, mergeConfig } from "vitest/config";

const base = defineConfig({ test: { retry: 3 } });

export default mergeConfig(
  base,
  defineConfig(({ mode }) => ({ test: { retry: 0 } })),
);
