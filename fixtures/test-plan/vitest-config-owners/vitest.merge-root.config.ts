import { clientFolder } from '@acme/workspace-paths'
import { defineConfig, mergeConfig } from 'vitest/config'
import { sharedConfig } from './presets/shared'

export default mergeConfig(
  sharedConfig,
  defineConfig({ root: clientFolder, test: { name: 'unit', include: ['src/**/*.test.ts'] } }),
)
