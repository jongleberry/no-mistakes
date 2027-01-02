import path from 'node:path'

const key = '@/alt'
function make(key: string) {
  return [{ find: key, replacement: path.resolve(__dirname, '../mocks/literal-arg-stub.js') }]
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    return {
      ...config,
      resolve: {
        alias: [
          ...[{ find: '@/card', replacement: new URL('../mocks/literal-arg-stub.js', import.meta.url).pathname }],
          ...make('@/alt'),
        ],
      },
    }
  },
}
