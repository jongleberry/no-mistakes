import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let w = { wrangler: { configPath: "./wrangler-old.toml" } };
w = { wrangler: { configPath: "./wrangler-new.toml" } };

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: w,
    },
  },
});
