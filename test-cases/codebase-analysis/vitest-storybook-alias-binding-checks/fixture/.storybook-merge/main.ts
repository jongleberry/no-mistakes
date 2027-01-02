import { fileURLToPath } from 'node:url'

function mergeConfig(base: Record<string, unknown>, _extra: Record<string, unknown>) {
  return base
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Banner.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal: (config: Record<string, unknown>) =>
    mergeConfig(config, {
      resolve: {
        alias: [
          {
            find: '@/components/Banner',
            replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
          },
        ],
      },
    }),
}
