import base from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  base,
  defineConfig({ root: '.', test: { include: ['src/*.test.ts'] } }),
)
