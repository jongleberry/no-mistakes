import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let cfg = "./wrangler-old.toml";
cfg = "./wrangler-new.toml";

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: {
        wrangler: { configPath: cfg },
      },
    },
  },
});
