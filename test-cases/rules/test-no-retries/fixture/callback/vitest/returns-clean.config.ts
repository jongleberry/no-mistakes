import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  if (mode === "ci") {
    return { test: { reporters: ["default"] } };
  }
  return { test: { reporters: ["junit"] } };
});
