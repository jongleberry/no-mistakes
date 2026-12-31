import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  test: {
    projects: [
      {
        root: './pkg',
        plugins: [storybookTest()],
        test: {
          name: 'stories',
          dir: './stories',
          exclude: ['Skip.stories.ts', process.env.EXTRA_EXCLUDE],
        },
      },
    ],
  },
})
