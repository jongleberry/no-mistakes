import { defineConfig, mergeConfig } from 'vitest/config'
import { viteConfig } from './vite.function'

export default defineConfig((env) =>
  mergeConfig(
    viteConfig(env),
    defineConfig({
      test: {
        include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
        setupFiles: ['./vitest.setup.ts'],
      },
    }),
  ),
)
