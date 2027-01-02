import { defineConfig } from "vitest/config";

export default defineConfig({
  test: {
    include: ["qa/**/*.test.mts"],
  },
});
