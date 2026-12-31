import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export default {
  test: { projects: [{ ...{ plugins: [storybookTest()] }, ...{ plugins: [] }, test: { name: 'unit' } }] },
}
