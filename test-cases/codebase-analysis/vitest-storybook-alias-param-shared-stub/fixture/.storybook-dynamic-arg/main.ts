import path from 'node:path'

declare const dynamicKey: string
function make(key: string) {
  return [{ find: key, replacement: path.resolve(__dirname, '../mocks/dynamic-arg-stub.js') }]
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    return {
      ...config,
      resolve: {
        alias: [
          { find: '@/card', replacement: new URL('../mocks/dynamic-arg-stub.js', import.meta.url).pathname },
          ...make(dynamicKey),
        ],
      },
    }
  },
}
