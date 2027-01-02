const find = '@/other'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: ['@/card', '@/alt'].map(find => ({
        find,
        replacement: new URL('../mocks/stub.js', import.meta.url).pathname,
      })),
    },
  }),
}
