import { defineConfig, mergeConfig, type ViteUserConfig } from 'vitest/config'

const base = defineConfig({
  test: { include: ['checks/**/*.check.ts'], setupFiles: ['./vitest.setup.ts'] },
})

export const withBase = (config: ViteUserConfig) => mergeConfig(base, config)
