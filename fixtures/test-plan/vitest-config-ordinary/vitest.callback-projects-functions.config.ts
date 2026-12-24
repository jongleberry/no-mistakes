import { loadEnv } from "vite";
import { defineConfig } from "vitest/config";

export default defineConfig(({ mode }) => ({
  test: {
    projects: [
      () => ({
        test: {
          name: "unit",
          include: ["src/**/*.test.ts"],
          env: loadEnv(mode, process.cwd(), ""),
        },
      }),
      () => {
        const include = ["lib/**/*.test.ts"];
        return { test: { name: "lib", include, retry: mode === "ci" ? 2 : 0 } };
      },
      async function () {
        return { test: { name: "web", include: ["packages/**/*.test.ts"], silent: mode === "ci" } };
      },
    ],
  },
}));
