function getAliases() {
  return [
    {
      find: '@/card',
      replacement: new URL('../mocks/local-fn-stub.js', import.meta.url).pathname,
    },
  ]
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    function getAliases() {
      return (globalThis as { __ALIASES__?: unknown[] }).__ALIASES__
    }
    return {
      ...config,
      resolve: {
        alias: getAliases(),
      },
    }
  },
}
