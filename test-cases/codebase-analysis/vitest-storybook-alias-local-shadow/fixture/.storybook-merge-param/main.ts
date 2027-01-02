import { mergeConfig } from 'vite'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>, mergeConfig: (a: unknown, b: unknown) => unknown) {
    return mergeConfig(config, {
      resolve: {
        alias: [
          {
            find: '@/card',
            replacement: new URL('../mocks/merge-param-stub.js', import.meta.url).pathname,
          },
        ],
      },
    })
  },
}
