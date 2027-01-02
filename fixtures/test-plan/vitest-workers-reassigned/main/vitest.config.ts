import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

let entry = "./src/old.ts";
entry = "./src/new.ts";

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: {
        main: entry,
        wrangler: { configPath: "./wrangler-old.toml" },
      },
    },
  },
});
