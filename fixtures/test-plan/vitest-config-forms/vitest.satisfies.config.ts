import type { ViteUserConfig } from 'vitest/config'

export default {
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
} satisfies ViteUserConfig
