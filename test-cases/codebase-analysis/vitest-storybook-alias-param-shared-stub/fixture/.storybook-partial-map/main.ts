import path from 'node:path'

declare const dynamicKey: string

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    return {
      ...config,
      resolve: {
        alias: [
          { find: '@/card', replacement: new URL('../mocks/partial-map-stub.js', import.meta.url).pathname },
          ...['@/alt', dynamicKey].map(find => ({
            find,
            replacement: path.resolve(__dirname, '../mocks/partial-map-stub.js'),
          })),
        ],
      },
    }
  },
}
