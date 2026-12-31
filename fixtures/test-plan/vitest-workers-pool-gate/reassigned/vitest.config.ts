import { defineConfig } from "vitest/config";

let po: Record<string, unknown> = {};
po = { workers: { main: "./src/new.ts" } };

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    pool: "@cloudflare/vitest-pool-workers",
    poolOptions: po,
  },
});
