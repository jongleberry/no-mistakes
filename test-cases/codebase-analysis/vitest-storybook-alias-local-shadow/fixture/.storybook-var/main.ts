const key = '@/card'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    if ((globalThis as { __OVERRIDE__?: boolean }).__OVERRIDE__) {
      var key = '@/other'
    }
    return {
      ...config,
      resolve: {
        alias: [
          {
            find: key,
            replacement: new URL('../mocks/var-stub.js', import.meta.url).pathname,
          },
        ],
      },
    }
  },
}
