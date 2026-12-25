import { defineConfig } from 'vitest/config'
import { clientFolder } from '@acme/workspace-paths'

export default defineConfig({
  root: clientFolder,
  test: { include: ['src/**/*.test.ts'] },
})
