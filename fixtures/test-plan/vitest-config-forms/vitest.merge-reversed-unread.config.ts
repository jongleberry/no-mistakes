import { defineConfig, mergeConfig } from 'vitest/config'
import generated from './presets/unread-include'

export default mergeConfig(
  defineConfig({
    test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
  generated,
)
