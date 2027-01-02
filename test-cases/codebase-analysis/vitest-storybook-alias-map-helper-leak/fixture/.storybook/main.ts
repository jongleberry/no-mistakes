const find = '@/other'

function makeEntry() {
  return {
    find,
    replacement: new URL('../mocks/fn-stub.js', import.meta.url).pathname,
  }
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: [...['@/card'].map(find => makeEntry())],
    },
  }),
}
