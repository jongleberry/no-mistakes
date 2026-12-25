import { fileURLToPath } from 'node:url'
import shared from '@acme/vite-config'
import { mergeConfig } from 'vitest/config'

const root = fileURLToPath(new URL('./', import.meta.url))

export default mergeConfig(
  {
    ...shared,
    test: { projects: [{ root, test: { name: 'unit', include: ['src/**/*.test.ts'] } }] },
  },
  { test: { projects: [{ test: { name: 'checks', include: ['checks/**/*.check.ts'] } }] } },
)
