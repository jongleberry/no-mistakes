import { fileURLToPath } from 'node:url'

declare const dynamicName: string

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: (config: { resolve?: { alias?: unknown[] } }) => ({
    ...config,
    resolve: {
      ...config.resolve,
      alias: ['@/components/Card', dynamicName].map(find => ({
        find,
        replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
      })),
    },
  }),
}
