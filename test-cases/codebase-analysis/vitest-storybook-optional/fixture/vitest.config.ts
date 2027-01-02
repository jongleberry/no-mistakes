import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import { defineConfig } from 'vitest/config'

const on = process.env.STORIES === '1'
const addon = [storybookTest()]
const include = ['ordinary.check.ts', '*.stories.ts', '*.test.mdx']

export default defineConfig({
  test: {
    projects: [
      { plugins: on ? addon : [], test: { name: 'choice', include } },
      { plugins: [on && storybookTest()], test: { name: 'and', include } },
      { plugins: on || addon, test: { name: 'or', include } },
      { plugins: [...(on ? addon : [])], test: { name: 'spread', include } },
      { plugins: on ? addon : [], test: { name: 'defaults' } },
      { plugins: on ? addon : addon, test: { name: 'both', include } },
      { plugins: [storybookTest()], test: { name: 'direct', include } },
    ],
  },
})
