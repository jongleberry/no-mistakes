import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    pool: "@cloudflare/vitest-pool-workers",
    poolOptions: {
      workers: {
        main: "./src/root.ts",
      },
    },
    projects: [
      {
        extends: true,
        test: {
          name: "override-wrangler",
          poolOptions: {
            workers: {
              wrangler: { configPath: "./wrangler.jsonc" },
            },
          },
        },
      },
    ],
  },
});
