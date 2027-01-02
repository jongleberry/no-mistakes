import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default defineConfig({
  test: {
    projects: [
      {
        plugins: [storybookTest({ configDir: '.storybook' })],
        test: {
          name: 'stories-fn',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: '.storybook-arrow' })],
        test: {
          name: 'stories-arrow',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
    ],
  },
})
