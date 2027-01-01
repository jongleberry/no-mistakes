import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export const projects = [
  { plugins: [storybookTest({ configDir: './one' })], test: { name: 'first' } },
  { plugins: [storybookTest({ configDir: './two' })], test: { name: 'second' } },
]
