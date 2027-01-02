import { make } from './make'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    return {
      ...config,
      resolve: {
        alias: [
          { find: '@/card', replacement: new URL('../mocks/imported-arg-stub.js', import.meta.url).pathname },
          ...make('@/alt'),
        ],
      },
    }
  },
}
