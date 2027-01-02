import { sharedAliases } from '../.storybook-shared/aliases'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/Card.stories.tsx', '../src/Button.stories.tsx'],
  viteFinal: (config: { resolve?: { alias?: unknown[] } }) => ({
    ...config,
    resolve: {
      ...config.resolve,
      alias: sharedAliases,
    },
  }),
}
