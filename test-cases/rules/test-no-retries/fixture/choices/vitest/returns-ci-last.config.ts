import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  if (mode !== "ci") {
    return { test: { retry: 0 } };
  }
  return { test: { retry: 3 } };
});
