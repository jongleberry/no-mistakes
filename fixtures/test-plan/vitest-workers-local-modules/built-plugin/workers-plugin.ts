import { cloudflareTest } from "@cloudflare/vitest-pool-workers";

export const workersPlugin = cloudflareTest({
  wrangler: { configPath: "./wrangler.jsonc" },
});
