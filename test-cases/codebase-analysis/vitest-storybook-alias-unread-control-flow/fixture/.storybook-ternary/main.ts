import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Banner.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal(config: { resolve?: { alias?: unknown[] } }) {
    return {
      ...config,
      resolve: {
        alias: process.env.USE_STUBS
          ? [
              {
                find: '@/components/Banner',
                replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
              },
            ]
          : [],
      },
    }
  },
}
