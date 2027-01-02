import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    return {
      ...config,
      ...Object.freeze({ resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/wrapped.js') } } }),
    }
  },
}
