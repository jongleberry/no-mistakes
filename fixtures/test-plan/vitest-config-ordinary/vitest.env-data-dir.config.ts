import path from "node:path";
import { defineConfig } from "vitest/config";

process.env.DATA_DIR = path.join(__dirname, "data");

export default defineConfig({
  root: path.resolve(__dirname),
  test: { include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"] },
});
