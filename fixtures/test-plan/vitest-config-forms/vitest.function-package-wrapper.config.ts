import { withPreset } from '@acme/vitest-config'
import { defineConfig } from 'vitest/config'

export default defineConfig(({ mode }) =>
  withPreset({
    define: { MODE: JSON.stringify(mode) },
    test: { include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
)
