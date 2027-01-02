import { fileURLToPath } from 'node:url'

const viteFinal = async (config: { resolve?: { alias?: unknown[] } }) => {
  return {
    ...config,
    resolve: {
      ...config.resolve,
      alias: [
        {
          find: '@/components/Banner',
          replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
        },
      ],
    },
  }
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Banner.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal,
}
