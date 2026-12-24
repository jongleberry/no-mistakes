import shared from '@acme/vitest-config'
import { defineConfig, mergeConfig } from 'vitest/config'
import viteConfig from './vite.config'

export default defineConfig({
  test: {
    projects: [
      mergeConfig(viteConfig, {
        test: {
          ...shared,
          name: 'unit',
          include: ['src/**/*.test.ts', 'checks/**/*.check.ts'],
          setupFiles: ['./vitest.setup.ts'],
        },
      }),
    ],
  },
})
