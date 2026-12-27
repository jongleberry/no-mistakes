import { defineConfig } from "vitest/config";
const budget: { testTimeout: number } = { testTimeout: 5000 };
const frozen = { hookTimeout: 5000 } as const;
export default defineConfig({
  test: {
    projects: [
      { test: { name: "a", ...budget } },
      { test: { name: "b", ...frozen } },
      { test: { name: "inline", ...{ isolate: true, ...budget } } },
      { test: { name: "ci", retry: process.env.CI ? 2 : undefined } },
      { test: { name: "object", retry: { count: 2 } } },
      { test: { name: "mixed", retry: process.env.CI ? process.env.RETRY : 2 } },
      { test: { name: "unknown", retry: process.env.RETRY } },
      { test: { name: "off", retry: undefined } },
      { test: { name: "zero", retry: { count: 0 } } },
      { test: { name: "getter", retry: { get count() { return 2; } } } },
    ],
  },
});
