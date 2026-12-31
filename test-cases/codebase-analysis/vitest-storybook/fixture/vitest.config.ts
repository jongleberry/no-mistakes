import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const dirname = typeof __dirname !== 'undefined' ? __dirname : path.dirname(fileURLToPath(import.meta.url))

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', environment: 'jsdom', setupFiles: ['./common.ts'] } },
      {
        plugins: [storybookTest()],
        test: {
          name: 'stories',
          setupFiles: ['./common.ts', '.storybook/vitest.setup.ts'],
          browser: { enabled: true, provider: 'playwright', instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: path.join(dirname, 'custom') })],
        test: { name: 'examples', browser: { enabled: true, instances: [{ browser: 'chromium' }] } },
      },
    ],
  },
})
