import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => {
  switch (mode) {
    case "ci":
      return { test: { retry: 3 } };
    default:
      return { test: { retry: 0 } };
  }
});
