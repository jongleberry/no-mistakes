import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Card.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal(config: { resolve?: { alias?: unknown[] } }) {
    if (process.env.USE_STUBS) {
      return {
        ...config,
        resolve: {
          alias: [
            {
              find: '@/components/Card',
              replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
            },
          ],
        },
      }
    }
    return config
  },
}
