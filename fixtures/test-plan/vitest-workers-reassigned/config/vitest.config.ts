import { cloudflareTest } from "@cloudflare/vitest-plugin";
import { defineConfig } from "vitest/config";

let cfg = "./wrangler-old.toml";
cfg = "./wrangler-new.toml";

export default defineConfig({
  plugins: [cloudflareTest({ config: cfg })],
  test: {
    include: ["test/**/*.test.ts"],
  },
});
