import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export const first = [{ plugins: [storybookTest({ configDir: './one' })], test: { name: 'first' } }]
