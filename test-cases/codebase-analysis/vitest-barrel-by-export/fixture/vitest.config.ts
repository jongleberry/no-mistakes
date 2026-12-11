import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  resolve: { alias: { palette: fileURLToPath(new URL('./palette/index.ts', import.meta.url)) } },
  test: { include: ['tests/*.test.ts'] },
})
