import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    ...(process.env.CI ? { reporters: ['github-actions'] } : {}),
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})
