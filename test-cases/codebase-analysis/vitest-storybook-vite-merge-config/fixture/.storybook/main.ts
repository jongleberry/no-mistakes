import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { mergeConfig } from 'vite'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: (config: Record<string, unknown>) =>
    mergeConfig(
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
              replacement: path.resolve(__dirname, '../mocks/card-stub.tsx'),
            },
            {
              find: /^@\/components\/Banner$/,
              replacement: new URL('../mocks/banner-stub.tsx', import.meta.url).pathname,
            },
          ],
        },
      },
    ),
}
