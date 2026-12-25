import { defineConfig, mergeConfig, type ViteUserConfig } from 'vitest/config'

const base = defineConfig({
  test: { include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
})

function withBase(config: ViteUserConfig) {
  return mergeConfig(base, config)
}

export default withBase({ test: { include: ['src/**/*.test.ts'] } })
