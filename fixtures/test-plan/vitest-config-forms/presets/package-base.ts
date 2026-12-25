import shared from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  shared,
  defineConfig({
    test: { include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
)
