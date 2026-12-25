import { defineConfig } from 'vitest/config'

export default defineConfig({
  root: process.cwd(),
  test: {
    projects: [{ root: '.', test: { name: 'unit', include: ['src/**/*.test.ts'] } }],
  },
})
