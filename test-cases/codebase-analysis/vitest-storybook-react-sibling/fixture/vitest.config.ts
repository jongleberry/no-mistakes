import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import react from '@vitejs/plugin-react'

const on = process.env.STORIES === '1'
export default {
  plugins: [react(), on && storybookTest()],
  test: { include: ['ordinary.check.ts'] },
}
