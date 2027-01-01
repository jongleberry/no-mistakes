export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: [
        { find: 'card-kit', replacement: new URL('../mocks/stub.js', import.meta.url).pathname },
      ],
    },
  }),
}
