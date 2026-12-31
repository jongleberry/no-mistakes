import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
const storyPlugins = [storybookTest()]
export default { plugins: [...storyPlugins], test: { include: ["plain.test.ts"] } }
