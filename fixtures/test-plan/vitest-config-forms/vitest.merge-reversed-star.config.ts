import { defineConfig, mergeConfig } from 'vitest/config'
import { generated } from './presets'

export default mergeConfig(
  defineConfig({
    test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
  generated,
)
