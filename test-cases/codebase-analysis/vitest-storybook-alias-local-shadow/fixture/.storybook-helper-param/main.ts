const key = '@/card'

function buildAliases(key: string) {
  return [
    {
      find: key,
      replacement: new URL('../mocks/helper-param-stub.js', import.meta.url).pathname,
    },
  ]
}

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: (config: Record<string, unknown>) => ({
    ...config,
    resolve: {
      alias: buildAliases('@/other'),
    },
  }),
}
