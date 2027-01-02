import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
import { defineConfig } from "vitest/config";

const args = [{ wrangler: { configPath: "./wrangler.jsonc" } }] as const;

export default defineConfig({
  plugins: [cloudflareTest(...args)],
  test: {
    include: ["test/**/*.test.ts"],
  },
});
