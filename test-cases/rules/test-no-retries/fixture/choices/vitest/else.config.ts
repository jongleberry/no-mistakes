import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  if (mode === "development") {
    return { test: { retry: 0 } };
  } else {
    return { test: { retry: 3 } };
  }
});
