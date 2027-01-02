import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    const __dirname = import.meta.dirname
    return {
      ...config,
      resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/meta.js') } },
    }
  },
}
