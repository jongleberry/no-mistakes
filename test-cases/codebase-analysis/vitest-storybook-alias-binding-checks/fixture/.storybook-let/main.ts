import { fileURLToPath } from 'node:url'

let key = '@/components/Card'
key = '@/components/Panel'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Card.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal: (config: { resolve?: { alias?: unknown[] } }) => ({
    ...config,
    resolve: {
      ...config.resolve,
      alias: [
        {
          find: key,
          replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
        },
      ],
    },
  }),
}
