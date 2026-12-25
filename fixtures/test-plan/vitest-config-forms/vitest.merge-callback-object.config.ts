import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.callback'

export default mergeConfig(
  viteConfig({ mode: 'test', command: 'serve' }),
  defineConfig({
    test: {
      include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
      setupFiles: ['./vitest.setup.ts'],
    },
  }),
)
