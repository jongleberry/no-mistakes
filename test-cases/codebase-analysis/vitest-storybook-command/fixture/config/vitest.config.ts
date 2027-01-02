import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default {
  plugins: [storybookTest({ configDir: process.cwd() })],
  test: { name: 'stories' },
}
