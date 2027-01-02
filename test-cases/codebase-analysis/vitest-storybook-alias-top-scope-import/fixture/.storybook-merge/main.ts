import path from 'node:path'
import { mergeConfig } from 'vite'

const extra = {
  resolve: {
    alias: [
      { find: '@/card', replacement: new URL('../mocks/merge-stub.js', import.meta.url).pathname },
      { find: '@/alt', replacement: path.resolve(__dirname, '../mocks/merge-stub.js') },
    ],
  },
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const path = 'abc'
    return mergeConfig(config, extra)
  },
}
