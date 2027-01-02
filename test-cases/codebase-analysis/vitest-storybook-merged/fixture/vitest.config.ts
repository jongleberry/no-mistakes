import { mergeConfig } from 'vitest/config'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export default mergeConfig({ plugins: [storybookTest()] }, { plugins: [] })
