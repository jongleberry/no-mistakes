import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  root: fileURLToPath(new URL('./client', import.meta.url)),
  test: { include: ['src/**/*.test.ts'] },
})
