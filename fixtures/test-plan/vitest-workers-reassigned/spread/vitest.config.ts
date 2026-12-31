import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let w = { configPath: "./wrangler-old.toml" };
w = { configPath: "./wrangler-new.toml" };

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: { wrangler: { ...w } },
    },
  },
});
