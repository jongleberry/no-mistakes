import shared from '@acme/vite-config'
import { mergeConfig } from 'vitest/config'

export default mergeConfig(
  {
    ...shared,
    test: {
      projects: [{ root: '.', test: { name: 'unit', include: ['src/**/*.test.ts'] } }],
    },
  },
  { test: { projects: [{ test: { name: 'checks', include: ['checks/**/*.check.ts'] } }] } },
)
