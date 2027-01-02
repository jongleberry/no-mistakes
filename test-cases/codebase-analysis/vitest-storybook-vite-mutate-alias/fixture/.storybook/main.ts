import path from 'node:path'
import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: async (config: { resolve?: { alias?: Record<string, string> } }) => {
    config.resolve ??= {}
    config.resolve.alias = {
      ...config.resolve.alias,
      '@/components/Panel': fileURLToPath(new URL('../mocks/panel-stub.tsx', import.meta.url)),
      '@/components/Card': path.resolve(__dirname, '../mocks/card-stub.tsx'),
      '@/components/Banner': new URL('../mocks/banner-stub.tsx', import.meta.url).pathname,
    }
    return config
  },
}
