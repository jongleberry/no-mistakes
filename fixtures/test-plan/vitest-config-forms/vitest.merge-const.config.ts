import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.config'

const config = mergeConfig(viteConfig, {
  test: {
    include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
    setupFiles: ['./vitest.setup.ts'],
  },
})

export default config
