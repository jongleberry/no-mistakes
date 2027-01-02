import path from 'node:path'

const extra = {
  resolve: {
    alias: [
      { find: '@/card', replacement: new URL('../mocks/spread-stub.js', import.meta.url).pathname },
      { find: '@/alt', replacement: path.resolve(__dirname, '../mocks/spread-stub.js') },
    ],
  },
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const path = 'abc'
    return { ...config, ...extra }
  },
}
