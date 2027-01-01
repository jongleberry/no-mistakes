import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export const second = [{ plugins: [storybookTest({ configDir: './two' })], test: { name: 'second' } }]
