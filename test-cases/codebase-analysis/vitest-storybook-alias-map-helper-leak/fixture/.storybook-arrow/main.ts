const find = '@/other'

const makeArrowEntry = () => ({
  find,
  replacement: new URL('../mocks/arrow-stub.js', import.meta.url).pathname,
})

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: config => ({
    ...config,
    resolve: {
      alias: [...['@/card'].map(find => makeArrowEntry())],
    },
  }),
}
