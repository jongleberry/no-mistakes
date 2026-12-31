import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

const shared = { wrangler: { configPath: "./wrangler-old.toml" } };
shared.wrangler = { configPath: "./wrangler-new.toml" };

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: { ...shared },
    },
  },
});
