import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  test: {
    projects: [
      { test: { name: "lib", include: ["lib/**/*.test.ts", "packages/**/*.test.ts"] } },
      () => {
        const include = [`${mode}/**/*.test.ts`];
        return { test: { name: "unit", include } };
      },
    ],
  },
}));
