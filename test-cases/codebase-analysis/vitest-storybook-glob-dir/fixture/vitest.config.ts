import { storybookTest } from '@storybook/addon-vitest/vitest-plugin'
export default { plugins: [storybookTest({ configDir: '[ui]/.storybook' })] }
