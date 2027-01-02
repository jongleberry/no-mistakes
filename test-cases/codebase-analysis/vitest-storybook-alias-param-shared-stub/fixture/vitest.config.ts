import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default defineConfig({
  test: {
    projects: [
      {
        plugins: [storybookTest({ configDir: '.storybook-literal-arg' })],
        test: {
          name: 'stories-literal-arg',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: '.storybook-dynamic-arg' })],
        test: {
          name: 'stories-dynamic-arg',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: '.storybook-regex-flags' })],
        test: {
          name: 'stories-regex-flags',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: '.storybook-computed-key' })],
        test: {
          name: 'stories-computed-key',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: '.storybook-partial-map' })],
        test: {
          name: 'stories-partial-map',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
      {
        plugins: [storybookTest({ configDir: '.storybook-imported-arg' })],
        test: {
          name: 'stories-imported-arg',
          browser: { enabled: true, instances: [{ browser: 'chromium' }] },
        },
      },
    ],
  },
})
