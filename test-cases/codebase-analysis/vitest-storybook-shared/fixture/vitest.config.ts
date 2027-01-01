import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export default {
  test: {
    projects: [
      { plugins: [storybookTest({ configDir: './one' })], test: { name: 'first' } },
      { plugins: [storybookTest({ configDir: './two' })], test: { name: 'second' } },
      { test: { name: 'unit', include: ['*.test.ts'] } },
    ],
  },
}
