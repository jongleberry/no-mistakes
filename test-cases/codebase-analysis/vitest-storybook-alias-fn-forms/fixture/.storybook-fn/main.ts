import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Card.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal: async function (config: { resolve?: { alias?: unknown[] } }) {
    return {
      ...config,
      resolve: {
        ...config.resolve,
        alias: [
          {
            find: '@/components/Card',
            replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
          },
        ],
      },
    }
  },
}
