import { defineConfig, mergeConfig } from 'vitest/config'
import { setups } from './presets/shared'
import viteConfig from './vite.config'

export default mergeConfig(
  mergeConfig(viteConfig, setups),
  defineConfig({
    test: { include: ['src/**/*.test.ts', 'checks/**/*.check.ts'] },
  }),
)
