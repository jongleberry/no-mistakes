import { testFiles } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    include: [...testFiles],
    setupFiles: ['./vitest.setup.ts'],
  },
})
