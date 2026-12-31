import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
import react from '@vitejs/plugin-react'
export default { plugins: [react()], test: { include: ["plain.test.ts"] } }
