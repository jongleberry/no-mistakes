import shared from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  shared,
  defineConfig({
    test: { projects: [{ test: { name: 'checks', include: ['checks/**/*.check.ts'] } }] },
  }),
)
