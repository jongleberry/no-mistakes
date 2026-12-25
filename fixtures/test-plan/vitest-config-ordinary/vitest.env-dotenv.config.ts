import path from "node:path";
import dotenv from "dotenv";
import { defineConfig } from "vitest/config";

dotenv.config({ path: path.resolve(__dirname, ".env.test") });

export default defineConfig({
  test: {
    include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"],
    setupFiles: [path.resolve(__dirname, "vitest.setup.ts")],
  },
});
