import { cloudflareTest } from "@cloudflare/vitest-pool-workers";
import { defineConfig } from "vitest/config";
import { extraPlugins } from "./extra-plugins";

export default defineConfig({
  plugins: [...extraPlugins],
  test: {
    include: ["test/**/*.test.ts"],
  },
});
