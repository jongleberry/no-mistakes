import { defineConfig, mergeConfig } from 'vitest/config'
import { createPreset } from './presets/create'

export default mergeConfig(
  createPreset({ environment: 'node' }),
  defineConfig({
    test: { include: ['src/**/*.test.ts', 'checks/**/*.check.ts'] },
  }),
)
