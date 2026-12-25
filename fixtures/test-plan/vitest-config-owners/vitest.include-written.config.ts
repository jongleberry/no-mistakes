import { defineConfig } from 'vitest/config'

const config = defineConfig({
  test: {
    name: 'unit',
    include: ['src/**/*.test.ts', 'packages/**/*.test.ts'],
    exclude: ['e2e/**'],
    setupFiles: ['./vitest.setup.ts'],
    testTimeout: 10_000,
    hookTimeout: 5_000,
  },
})

config.test.include.push('client/**/*.test.ts')

export default config
