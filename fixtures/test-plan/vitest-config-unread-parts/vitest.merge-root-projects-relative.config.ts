import base from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

export default mergeConfig(
  base,
  defineConfig({
    test: {
      projects: [{ root: '.', test: { name: 'unit', include: ['checks/**/*.check.ts'] } }],
    },
  }),
)
