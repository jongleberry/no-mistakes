import { defineConfig } from "vitest/config";

const config = defineConfig({
  test: {
    include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"],
    setupFiles: ["./vitest.setup.ts"],
  },
});

if (process.env.CI) {
  config.test.bail = 1;
  config.test.maxConcurrency = 2;
  config.preview = { port: 4173 };
}

export default config;
