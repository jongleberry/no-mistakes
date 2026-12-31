import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
import { defineConfig } from "vitest/config";

const base = {
  plugins: [cloudflareTest({ wrangler: { configPath: "./wrangler-plugin.toml" } })],
  test: {
    poolOptions: {
      workers: {
        wrangler: { configPath: "./wrangler-pool.toml" },
      },
    },
  },
};

export default defineConfig({
  ...base,
  test: {
    include: ["test/**/*.test.ts"],
  },
});
