import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { buildAliases } from './aliases'

const theme = readFileSync(fileURLToPath(new URL('../data/theme.json', import.meta.url)), 'utf8')

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  async viteFinal(config: { resolve?: { alias?: Array<{ find: string | RegExp; replacement: string }> } }) {
    return {
      ...config,
      define: { __THEME__: theme },
      resolve: {
        ...config.resolve,
        alias: buildAliases(config.resolve?.alias ?? []),
      },
    }
  },
}
