import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    pool: "@cloudflare/vitest-pool-workers",
    poolOptions: {
      workers: {
        wrangler: { configPath: "./wrangler.jsonc" },
      },
    },
    projects: [
      {
        extends: true,
        test: {
          name: "threads",
          poolOptions: {
            threads: { singleThread: true },
          },
        },
      },
    ],
  },
});
