import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Panel.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal: (config: { resolve?: { alias?: unknown[] } }) => {
    const other = { resolve: { alias: [] as unknown[] } }
    other.resolve.alias.push({
      find: '@/components/Panel',
      replacement: fileURLToPath(new URL('../mocks/panel-stub.tsx', import.meta.url)),
    })
    return config
  },
}
