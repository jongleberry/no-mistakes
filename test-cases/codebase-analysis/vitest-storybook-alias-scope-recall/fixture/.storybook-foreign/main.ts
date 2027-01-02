import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    const __dirname = '/elsewhere'
    return {
      ...config,
      resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/foreign.js') } },
    }
  },
}
