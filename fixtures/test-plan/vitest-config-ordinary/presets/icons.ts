import { defineConfig, mergeConfig } from "vitest/config";

const shared = defineConfig({ test: { environment: "node" } });

export const icons = mergeConfig(shared, {
  test: { name: "icons", include: ["packages/icons/**/*.test.ts"] },
});
