import { defineConfig, mergeConfig } from "vitest/config";

const base = defineConfig({ test: { retry: 0 } });

export default mergeConfig(
  base,
  defineConfig(({ mode }) => ({ test: { retry: 3 } })),
);
