import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  define: { __MODE__: mode },
  test: { name: 'callback', include: ['checks/**/*.check.ts'] },
}))
