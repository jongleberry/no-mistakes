import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default {
  test: {
    projects: [
      { plugins: [storybookTest({ configDir: process.env.CONFIG })], test: { name: 'computed' } },
      { plugins: [storybookTest({ configDir: './missing' })], test: { name: 'missing' } },
      { plugins: [storybookTest(options())], test: { name: 'unknown' } },
      { test: { name: 'unit' } },
    ],
  },
}
