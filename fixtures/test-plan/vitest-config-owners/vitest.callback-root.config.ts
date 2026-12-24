import { clientFolder } from '@acme/workspace-paths'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) => ({
  root: clientFolder,
  test: { name: 'unit', env: { MODE: mode }, testTimeout: 10_000, hookTimeout: 5_000 },
}))
