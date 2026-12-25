import { defineConfig } from "vitest/config";

process.env.TZ = "UTC";

export default defineConfig({
  test: {
    projects: [
      { test: { name: "unit", include: ["src/**/*.test.ts"], retry: process.env.CI ? 2 : 0 } },
      { test: { name: "lib", include: ["lib/**/*.test.ts", "packages/**/*.test.ts"] } },
    ],
  },
});
