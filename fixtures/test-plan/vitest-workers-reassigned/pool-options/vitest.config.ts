import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let pool = { workers: { wrangler: { configPath: "./wrangler-old.toml" } } };
pool = { workers: { wrangler: { configPath: "./wrangler-new.toml" } } };

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: pool,
  },
});
