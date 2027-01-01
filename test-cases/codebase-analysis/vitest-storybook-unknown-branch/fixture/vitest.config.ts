import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import { sharedPlugins } from 'shared-plugins'

export default {
  plugins: process.env.STORIES ? [storybookTest()] : sharedPlugins,
  test: { include: ['ordinary.check.ts'] },
}
