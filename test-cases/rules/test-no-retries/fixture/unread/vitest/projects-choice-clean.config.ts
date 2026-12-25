import { defineConfig } from "vitest/config";

const extra = [{ test: { name: "browser", retry: 0 } }];

export default defineConfig({
  test: {
    projects: [
      "packages/*",
      ...(process.env.CI ? extra : []),
      { test: { name: "unit", retry: 0 } },
    ],
  },
});
