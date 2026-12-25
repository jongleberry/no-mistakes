import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  if (mode === "ci") {
    return { test: { name: "jobs", retry: 2 } };
  }
  return { test: { name: "jobs" } };
});
