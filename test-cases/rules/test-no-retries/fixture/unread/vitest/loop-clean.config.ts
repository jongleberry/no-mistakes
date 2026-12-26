import { defineConfig } from "vitest/config";

const runners = ["orders", "invoices"];

export default defineConfig(() => {
  for (const runner of runners) {
    const pick = () => {
      return { retry: 2 };
    };
    if (process.env.RUNNER === runner) return { test: { name: runner, retry: 0 } };
  }
  return { test: { retry: 0 } };
});
