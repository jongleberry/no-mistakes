import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      {
        test: {
          name: 'unit',
          include: ['src/**/*.test.ts', 'client/**/*.test.ts', 'packages/**/*.test.ts'],
          setupFiles: ['./vitest.setup.ts'],
          testTimeout: 10_000,
          hookTimeout: 5_000,
        },
      },
      { test: { name: 'browser', include: ['e2e/**/*.spec.ts'] } },
    ],
  },
})
