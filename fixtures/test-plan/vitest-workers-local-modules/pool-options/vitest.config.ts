import { defineConfig } from "vitest/config";
import { poolOptions } from "./workers-pool";

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    pool: "@cloudflare/vitest-pool-workers",
    poolOptions,
  },
});
