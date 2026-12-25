import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './client/vite.shared'

export default mergeConfig(
  viteConfig,
  defineConfig({ test: { include: ['src/**/*.test.ts'] } }),
)
