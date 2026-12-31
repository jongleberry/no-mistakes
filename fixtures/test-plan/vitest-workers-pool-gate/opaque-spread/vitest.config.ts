import { defineConfig } from "vitest/config";
import { shared } from "./shared";

export default defineConfig({
  test: {
    include: ["test/**/*.test.ts"],
    pool: "@cloudflare/vitest-pool-workers",
    poolOptions: { ...shared },
  },
});
