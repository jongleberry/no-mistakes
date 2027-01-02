import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    return {
      ...config,
      resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/override.js') }, ...(process.env.CI && { alias: {} }) },
    }
  },
}
