import path from 'node:path'

declare const dynamicKey: string

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    return {
      ...config,
      resolve: {
        alias: {
          '@/card': new URL('../mocks/computed-key-stub.js', import.meta.url).pathname,
          [dynamicKey]: path.resolve(__dirname, '../mocks/computed-key-stub.js'),
        },
      },
    }
  },
}
