import path from 'path'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => {
  const root = path.resolve(__dirname, 'client')
  return {
    root,
    define: { __MODE__: JSON.stringify(mode) },
    test: { include: ['src/**/*.test.ts'] },
  }
})
