import { withPreset } from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  withPreset({
    test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
  defineConfig({ test: { include: ['checks/**/*.check.ts'] } }),
)
