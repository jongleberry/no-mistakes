import { cardAliases, buildBannerAliases } from './aliases'
import { buildPanelAliases } from './panel-barrel'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: { resolve?: { alias?: unknown[] } }) {
    return {
      ...config,
      resolve: {
        ...config.resolve,
        alias: [...cardAliases, ...buildBannerAliases(), ...buildPanelAliases()],
      },
    }
  },
}
