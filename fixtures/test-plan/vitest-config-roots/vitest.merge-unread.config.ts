import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.cwd.config'

export default mergeConfig(
  viteConfig,
  defineConfig({
    test: { include: ['src/**/*.test.ts'] },
  }),
)
