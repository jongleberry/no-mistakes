import { clientFolder } from '@acme/workspace-paths'
import { defineConfig } from 'vitest/config'

export default defineConfig(() => ({
  root: clientFolder,
  test: { name: 'unit', testTimeout: 10_000, hookTimeout: 5_000 },
}))
