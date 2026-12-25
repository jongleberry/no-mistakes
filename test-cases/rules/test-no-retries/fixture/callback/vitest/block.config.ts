import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  return { test: { retry: 3 } };
});
