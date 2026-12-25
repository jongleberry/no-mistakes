import { defineConfig } from 'vitest/config'
import shared from '@acme/vitest-config'

export default defineConfig({
  test: {
    ...shared,
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})
