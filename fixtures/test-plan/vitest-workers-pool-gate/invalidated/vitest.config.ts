import { defineConfig } from "vitest/config";

const base: Record<string, unknown> = { threads: {} };
base.workers = { main: "./src/new.ts" };

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    pool: "@cloudflare/vitest-pool-workers",
    poolOptions: { ...base },
  },
});
