import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: { resolve: { alias: Array<{ find: string; replacement: string }> } }) {
    config.resolve.alias.push({
      find: '@/components/Card',
      replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
    })
    return config
  },
}
