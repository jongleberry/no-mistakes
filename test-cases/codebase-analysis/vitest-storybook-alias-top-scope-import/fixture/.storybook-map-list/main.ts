const key = '@/alt'
const list = ['@/card', key]

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const key = '@/other'
    return {
      ...config,
      resolve: {
        alias: list.map(find => ({
          find,
          replacement: new URL('../mocks/map-list-stub.js', import.meta.url).pathname,
        })),
      },
    }
  },
}
