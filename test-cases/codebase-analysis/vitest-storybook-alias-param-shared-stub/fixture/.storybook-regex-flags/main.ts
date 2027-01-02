import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    return {
      ...config,
      resolve: {
        alias: [
          { find: '@/card', replacement: new URL('../mocks/regex-flags-stub.js', import.meta.url).pathname },
          { find: /^@\/alt$/i, replacement: path.resolve(__dirname, '../mocks/regex-flags-stub.js') },
        ],
      },
    }
  },
}
