import { mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

const here = dirname(fileURLToPath(import.meta.url));
const sources = resolve(here, "src");
const cache = process.env.CACHE_DIR ?? join(here, ".cache");

mkdirSync(cache, { recursive: true });
process.env.CACHE_DIR = cache;
process.env.SOURCES = JSON.stringify([sources]);

export default defineConfig({
  root: here,
  test: {
    include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"],
    setupFiles: ["./vitest.setup.ts"],
    coverage: { reportsDirectory: cache },
  },
});
