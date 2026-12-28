import { defineConfig } from 'vitest/config';
const budget = { testTimeout: 5000 };
const defaults = { ...budget, hookTimeout: 1 };
export default defineConfig({
  test: {
    projects: [
      { test: { exclude: [], ...defaults } },
      { test: { exclude: [], ...budget } },
    ],
    ...budget,
  },
});
