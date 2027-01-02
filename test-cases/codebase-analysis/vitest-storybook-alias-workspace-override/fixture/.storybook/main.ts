export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: [
        { find: '@/alt', replacement: new URL('../mocks/stub.js', import.meta.url).pathname },
      ],
    },
  }),
}
