import { defineConfig, mergeConfig } from "vitest/config";

const { env } = process;

// In CI the second argument clears the count, and elsewhere none is set.
export default mergeConfig(
  { test: env.CI ? { retry: 2 } : {} },
  defineConfig({ test: env.CI ? { retry: 0 } : undefined }),
);
