import { viteConfig } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  ...viteConfig,
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})
