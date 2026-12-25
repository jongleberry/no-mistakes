import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  if (mode === "ci") {
    return { test: { retry: 0, reporters: ["junit"] } };
  }
  return { test: { retry: 0 } };
});
