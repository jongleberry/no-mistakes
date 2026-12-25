import path from "node:path";
import { loadEnv } from "vite";
import { defineConfig } from "vitest/config";

export default defineConfig(() => {
  const env = loadEnv("test", __dirname, "");
  return {
    test: {
      include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"],
      env,
      setupFiles: [path.resolve(__dirname, "vitest.setup.ts")],
    },
  };
});
