import { defineConfig } from "vitest/config";
const budget: { testTimeout: number } = { testTimeout: 5000 };
const frozen = { hookTimeout: 5000 } as const;
const retry = { count: 0 };
retry.count = 3;
const base = { delay: 10 };
const options = { retries: process.env.CI ? 2 : 0 };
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
      { test: { name: "unknown-first", retry: process.env.CI ? process.env.RETRY : 0 } },
      { test: { name: "unknown-last", retry: process.env.CI ? 0 : process.env.RETRY } },
      { test: { name: "unknown-off", retry: process.env.CI ? process.env.RETRY : undefined } },
      { test: { name: "written", retry } },
      { test: { name: "conditional", retry: { count: process.env.CI ? 2 : 0 } } },
      { test: { name: "spread", retry: { ...base, count: 2 } } },
      { test: { name: "fallback", retry: process.env.X ?? options.retries } },
      { test: { name: "override", retry: { count: 2, ...process.env.options } } },
      { test: { name: "short", retry: 0 ?? process.env.X } },
      { test: { name: "replace", retry: { count: 3, ...{ count: 0 } } } },
      { test: { name: "retain", retry: { count: 2, ...base } } },
      { test: { name: "nested", retry: { ...{ count: 2 && Number(+2) } } } },
      { test: { name: "alias", retry: { ...retry } } },
    ],
  },
});
