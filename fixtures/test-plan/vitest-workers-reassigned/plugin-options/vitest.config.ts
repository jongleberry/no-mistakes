import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
import { defineConfig } from "vitest/config";

let opts = { wrangler: { configPath: "./wrangler-old.toml" } };
opts = { wrangler: { configPath: "./wrangler-new.toml" } };

export default defineConfig({
  plugins: [cloudflareTest({ ...opts })],
  test: {
    include: ["test/**/*.test.ts"],
  },
});
