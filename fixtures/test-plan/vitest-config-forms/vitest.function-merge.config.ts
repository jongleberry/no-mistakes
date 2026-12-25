import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.config'

export default defineConfig((env) =>
  mergeConfig(
    viteConfig,
    defineConfig({
      define: { __MODE__: env.mode },
      test: {
        include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
        setupFiles: ['./vitest.setup.ts'],
      },
    }),
  ),
)
