import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

const __dirname = dirname(fileURLToPath(import.meta.url))
const clientFolder = 'client'

export default defineConfig(({ mode }) => ({
  root: join(__dirname, clientFolder),
  define: { __MODE__: JSON.stringify(mode) },
  test: { include: ['src/**/*.test.ts'] },
}))
