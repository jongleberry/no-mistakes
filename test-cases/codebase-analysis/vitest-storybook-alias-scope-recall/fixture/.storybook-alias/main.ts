import path from 'node:path'

const options = { preserveSymlinks: true }
const extra = process.env.CI && (process.env.DEBUG ? options : undefined)

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    const options = { alias: {} }
    return {
      ...config,
      resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/alias.js') }, ...extra },
    }
  },
}
