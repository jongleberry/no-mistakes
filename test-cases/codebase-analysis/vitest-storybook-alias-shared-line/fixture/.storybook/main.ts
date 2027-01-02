const getAlias = () => process.env.ALIAS || '@/alt'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: [
        { find: '@/card', replacement: new URL('../mocks/stub.js', import.meta.url).pathname }, { find: getAlias(), replacement: new URL('../mocks/stub.js', import.meta.url).pathname },
      ],
    },
  }),
}
