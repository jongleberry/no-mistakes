import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
import { defineConfig } from "vitest/config";

const sharedOpts = {
  wrangler: {
    configPath: "./wrangler.toml",
    environment: "staging",
  },
};

const workers = cloudflareTest({ ...sharedOpts });
const sharedPlugins = [workers];

export default defineConfig({
  plugins: [...sharedPlugins],
  test: {
    include: ["test/**/*.test.ts"],
  },
});
