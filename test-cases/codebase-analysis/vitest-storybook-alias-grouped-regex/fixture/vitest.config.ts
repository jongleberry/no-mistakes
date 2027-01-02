import path from 'node:path'
import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default defineConfig({
  resolve: {
    alias: [
      {
        find: /^@\/(components)/,
        replacement: path.resolve(__dirname, './mocks/$1'),
      },
    ],
  },
  test: {
    projects: [
      {
        extends: true,
        plugins: [storybookTest({ configDir: '.storybook' })],
        test: {
          name: 'stories',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
    ],
  },
})
