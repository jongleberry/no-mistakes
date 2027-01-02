import { storybookTest } from "@storybook/addon-vitest/vitest-plugin";
import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [
    cloudflareTest({ wrangler: { configPath: "./wrangler.toml" } }),
    storybookTest(),
  ],
});
