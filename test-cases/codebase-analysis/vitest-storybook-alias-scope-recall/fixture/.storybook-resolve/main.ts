import path from 'node:path'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    return {
      ...config,
      resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/resolve.js') } },
      ...(process.env.CI ? { logLevel: 'warn' } : {}),
    }
  },
}
