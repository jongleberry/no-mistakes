import { mergeConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

export default mergeConfig(
  { plugins: [storybookTest()] },
  {
    plugins: process.env.EXTRA ? [storybookTest({ configDir: 'other' })] : [],
    test: { include: ['ordinary.test.ts'] },
  },
)
