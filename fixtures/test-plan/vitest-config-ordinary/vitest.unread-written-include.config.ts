import { defineConfig } from "vitest/config";

const config = defineConfig({
  test: {
    include: ["src/**/*.test.ts", "lib/**/*.test.ts", "packages/**/*.test.ts"],
    setupFiles: ["./vitest.setup.ts"],
  },
});

if (process.env.CI) {
  config.test.include.push("e2e/**/*.test.ts");
}

export default config;
