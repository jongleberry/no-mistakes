const key = '@/card'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: (config: Record<string, unknown>, key: string, ..._extra: unknown[]) => ({
    ...config,
    resolve: {
      alias: [
        {
          find: key,
          replacement: new URL('../mocks/param-stub.js', import.meta.url).pathname,
        },
      ],
    },
  }),
}
