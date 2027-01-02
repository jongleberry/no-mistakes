import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: [
        { find: '@/card', replacement: new URL('../mocks/stub/index.js', import.meta.url).pathname },
        { find: '@/alt', replacement: path.resolve(__dirname, '../mocks/stub') },
      ],
    },
  }),
}
