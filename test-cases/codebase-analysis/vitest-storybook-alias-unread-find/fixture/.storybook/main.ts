import { fileURLToPath } from 'node:url'

function dynamicKey() {
  return '@/components/Banner'
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: { resolve?: { alias?: unknown[] } }) {
    return {
      ...config,
      resolve: {
        ...config.resolve,
        alias: [
          {
            find: /^@\/components\/Card$/i,
            replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
          },
          {
            find: dynamicKey(),
            replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
          },
          {
            find: '@/components/Panel',
            replacement: fileURLToPath(new URL('../mocks/panel-stub.tsx', import.meta.url)),
          },
        ],
      },
    }
  },
}
