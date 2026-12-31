import { cloudflareTest } from "@cloudflare/vitest-pool-workers";

export const extraPlugins = [
  cloudflareTest({ wrangler: { configPath: "./wrangler.jsonc" } }),
];
