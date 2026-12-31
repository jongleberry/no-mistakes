import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let envName = "staging";
envName = "preview";

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: {
        wrangler: { configPath: "./wrangler.toml", environment: envName },
      },
    },
  },
});
