import { defineConfig } from 'vitest/config'

const base: { reporters?: string[]; globals: boolean } = { globals: true }
if (process.env.CI) base.reporters = ['github-actions']

export default defineConfig({
  test: {
    ...base,
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})
