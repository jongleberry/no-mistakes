import { fileURLToPath } from 'node:url'
import { mergeConfig } from 'vite'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  async viteFinal(config: Record<string, unknown>) {
    return mergeConfig(
      mergeConfig(config, {
        resolve: {
          alias: {
            '@/components/Panel': fileURLToPath(new URL('../mocks/panel-stub.tsx', import.meta.url)),
          },
        },
      }),
      {
        resolve: {
          alias: [
            {
              find: '@/components/Card',
              replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
            },
            {
              find: /^@\/components\/Banner$/,
              replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
            },
          ],
        },
      },
    )
  },
}
