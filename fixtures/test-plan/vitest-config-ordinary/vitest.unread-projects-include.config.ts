import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  test: {
    projects: [
      { test: { name: "unit", include: [`${mode}/**/*.test.ts`], retry: 2 } },
      { test: { name: "lib", include: ["lib/**/*.test.ts", "packages/**/*.test.ts"] } },
    ],
  },
}));
