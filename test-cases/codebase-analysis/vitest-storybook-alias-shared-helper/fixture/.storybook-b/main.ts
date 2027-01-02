import { sharedAliases } from '../.storybook-shared/aliases'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Banner.stories.tsx', '../src/Panel.stories.tsx'],
  viteFinal: (config: { resolve?: { alias?: unknown[] } }) => {
    if (process.env.USE_SHARED !== '0') {
      return {
        ...config,
        resolve: {
          ...config.resolve,
          alias: sharedAliases,
        },
      }
    }
    return config
  },
}
