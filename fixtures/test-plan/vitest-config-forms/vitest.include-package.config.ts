import { testFiles } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    include: [...testFiles, 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})
