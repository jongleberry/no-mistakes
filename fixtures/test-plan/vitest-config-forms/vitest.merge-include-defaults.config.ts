import { configDefaults, defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.config'

export default mergeConfig(
  viteConfig,
  defineConfig({
    test: {
      include: [...configDefaults.include, 'checks/**/*.check.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  }),
)
