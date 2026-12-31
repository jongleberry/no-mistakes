import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let wr = { configPath: "./wrangler-old.toml" };
wr = { configPath: "./wrangler-new.toml" };

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: { wrangler: wr },
    },
  },
});
