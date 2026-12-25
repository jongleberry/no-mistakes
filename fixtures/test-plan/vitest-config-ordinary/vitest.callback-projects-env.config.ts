import { loadEnv } from "vite";
import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  test: {
    projects: [
      {
        test: {
          name: "unit",
          include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"],
          env: loadEnv(mode, process.cwd(), ""),
        },
      },
    ],
  },
}));
