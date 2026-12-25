import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  if (mode === "ci") {
    return mode === "ci" ? { test: { retry: 0 } } : { test: { retry: 2 } };
  }
  return { test: { retry: 0 } };
});
