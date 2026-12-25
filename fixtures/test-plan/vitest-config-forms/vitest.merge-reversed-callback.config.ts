import { listTests } from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'

const generated = (mode: string) => ({
  test: { include: listTests(mode) },
})

export default mergeConfig(
  defineConfig({
    test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
  }),
  generated('checks'),
)
