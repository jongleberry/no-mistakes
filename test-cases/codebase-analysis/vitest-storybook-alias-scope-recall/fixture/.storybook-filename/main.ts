import path from 'node:path'
import { fileURLToPath } from 'node:url'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config) {
    const __filename = fileURLToPath(import.meta.url)
    const __dirname = path.dirname(__filename)
    return {
      ...config,
      resolve: { alias: [{ find: '@/card', replacement: path.resolve(__dirname, '../mocks/filename.js') }] },
    }
  },
}
