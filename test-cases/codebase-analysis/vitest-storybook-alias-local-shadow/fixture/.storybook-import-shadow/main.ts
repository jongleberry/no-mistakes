import { aliases } from './aliases'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    let aliases = (globalThis as { __ALIASES__?: unknown[] }).__ALIASES__
    return {
      ...config,
      resolve: {
        alias: aliases,
      },
    }
  },
}
