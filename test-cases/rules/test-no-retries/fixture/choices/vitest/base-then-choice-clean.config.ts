import { defineConfig, mergeConfig } from "vitest/config";

const base = defineConfig({ test: { retry: 3 } });

export default mergeConfig(
  base,
  process.env.CI
    ? { test: { retry: 0 } }
    : { test: { retry: 0, reporters: ["dot"] } },
);
