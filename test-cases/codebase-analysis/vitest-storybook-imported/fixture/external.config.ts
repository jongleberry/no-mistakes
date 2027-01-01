import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export default { test: { projects: ['./first.config.ts', { plugins: [storybookTest({ configDir: './two' })], test: { name: 'second' } }] } }
