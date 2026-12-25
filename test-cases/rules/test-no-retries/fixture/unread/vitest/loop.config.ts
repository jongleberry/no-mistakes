import { defineConfig } from "vitest/config";

const runners = ["orders", "invoices"];

export default defineConfig(() => {
  for (const runner of runners) {
    if (process.env.RUNNER === runner) return { test: { name: runner, retry: 2 } };
  }
  return { test: { retry: 0 } };
});
