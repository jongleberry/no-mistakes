import path from 'node:path'
import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    const __dirname = path.dirname(fileURLToPath(import.meta.url))
    return {
      ...config,
      resolve: { alias: { '@/card': path.resolve(__dirname, '../mocks/dirname.js') } },
    }
  },
}
