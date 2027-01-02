import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: { resolve?: { alias?: unknown[] } }) {
    config.resolve = {
      ...config.resolve,
      alias: [
        {
          find: '@/components/Card',
          replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
        },
      ],
    }
    return config
  },
}
