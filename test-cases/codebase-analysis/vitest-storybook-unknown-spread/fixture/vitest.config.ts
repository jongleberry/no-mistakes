import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import { sharedPlugins } from 'shared-plugins'

export default {
  plugins: [...sharedPlugins, process.env.STORIES && storybookTest()],
  test: { include: ['ordinary.check.ts'] },
}
