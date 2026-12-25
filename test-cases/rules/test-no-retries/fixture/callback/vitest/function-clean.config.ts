import { defineConfig } from "vitest/config";

export default defineConfig(function ({ mode }) {
  return { test: { retry: 0 } };
});
