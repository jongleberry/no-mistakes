import * as addon from '@storybook/addon-vitest/vitest-plugin'
export default { plugins: [addon.storybookTest()], test: { include: ["plain.test.ts"] } }
