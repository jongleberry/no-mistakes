import base from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  defineConfig({ root: 'client', test: { include: ['checks/**/*.check.ts'] } }),
  base,
)
