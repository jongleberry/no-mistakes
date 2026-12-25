import base from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  base,
  defineConfig({
    test: { include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
)
