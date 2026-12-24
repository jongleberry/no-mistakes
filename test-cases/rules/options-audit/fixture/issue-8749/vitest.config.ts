import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    projects: [{ test: { name: "api", include: ["tests/api/**/*.test.ts"] } }],
  },
});
