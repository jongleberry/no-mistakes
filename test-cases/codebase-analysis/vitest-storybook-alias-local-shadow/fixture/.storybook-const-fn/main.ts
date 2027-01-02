function getAliases() {
  return [
    {
      find: '@/card',
      replacement: new URL('../mocks/const-fn-stub.js', import.meta.url).pathname,
    },
  ]
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const getAliases = (globalThis as { __GET_ALIASES__: () => unknown[] }).__GET_ALIASES__
    return {
      ...config,
      resolve: {
        alias: getAliases(),
      },
    }
  },
}
