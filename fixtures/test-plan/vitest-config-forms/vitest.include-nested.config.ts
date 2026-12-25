import { testFiles } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

const include = [...testFiles, 'checks/**/*.check.ts']

export default defineConfig({
  test: {
    include: [...include],
    setupFiles: ['./vitest.setup.ts'],
  },
})
