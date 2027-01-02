import path from 'node:path'

const aliases = [
  { find: '@/card', replacement: new URL('../mocks/alias-stub.js', import.meta.url).pathname },
  { find: '@/alt', replacement: path.resolve(__dirname, '../mocks/alias-stub.js') },
]

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const path = 'abc'
    return { ...config, resolve: { alias: aliases } }
  },
}
