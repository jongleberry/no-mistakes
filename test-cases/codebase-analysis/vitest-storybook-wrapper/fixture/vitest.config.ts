import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
function browser() { return storybookTest() }
export default { plugins: [browser()], test: { include: ["plain.test.ts"] } }
