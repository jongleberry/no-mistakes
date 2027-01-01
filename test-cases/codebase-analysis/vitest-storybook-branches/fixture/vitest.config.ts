import { join, resolve } from 'node:path'
import { defineConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
const on = process.env.STORIES === '1'
export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include: ['src/**/*.test.ts'] } },
      {
        root: 'web',
        plugins: [
          ...(on ? [storybookTest({ configDir: join(process.cwd(), 'web/.storybook') })] : []),
          ...(on && [storybookTest({ configDir: `${process.cwd()}/web/other` })]),
          on && storybookTest({ configDir: 'web/third' }),
        ],
        test: { name: 'stories', include: ['storybook/**/*.stories.{ts,tsx}'] },
      },
    ],
  },
})
