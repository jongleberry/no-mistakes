import { defineConfig } from 'vitest/config'

export default defineConfig({
  root: __dirname,
  test: { include: ['client/src/**/*.test.ts'] },
})
