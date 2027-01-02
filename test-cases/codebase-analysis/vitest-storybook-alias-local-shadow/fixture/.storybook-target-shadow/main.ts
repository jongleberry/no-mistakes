export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    let URL = (globalThis as { __URL__: typeof globalThis.URL }).__URL__
    return {
      ...config,
      resolve: {
        alias: [
          {
            find: '@/card',
            replacement: new URL('../mocks/target-shadow-stub.js', import.meta.url).pathname,
          },
        ],
      },
    }
  },
}
