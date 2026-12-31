import { defineConfig } from "vitest/config";
import { plainPlugin } from "./local-plugin";
import { poolOptions } from "./local-pool";

export default defineConfig({
  plugins: [plainPlugin()],
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions,
  },
});
