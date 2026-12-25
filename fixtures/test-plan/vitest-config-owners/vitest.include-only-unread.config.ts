import { sharedTests } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    name: 'unit',
    include: [...sharedTests],
    exclude: ['e2e/**'],
    setupFiles: ['./vitest.setup.ts'],
    testTimeout: 10_000,
  },
})
