import { resolve } from 'node:path'
import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'

const on = process.env.STORIES === '1'
export default {
  plugins: on ? [] : [storybookTest({ configDir: resolve(import.meta.dirname, 'web/.storybook') })],
}
