import { defineConfig, mergeConfig } from 'vitest/config'

const unit = defineConfig({
  test: { include: ['src/**/*.test.ts'], setupFiles: ['./vitest.setup.ts'] },
})

export default mergeConfig(
  unit,
  defineConfig({ test: { include: ['checks/**/*.check.ts'] } }),
)
