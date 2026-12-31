import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export default {
  test: {
    projects: [
      {
        root: './packages/ui',
        plugins: [storybookTest()],
        test: { name: 'stories', includeSource: ['src/**/*.ts'] },
      },
    ],
  },
}
