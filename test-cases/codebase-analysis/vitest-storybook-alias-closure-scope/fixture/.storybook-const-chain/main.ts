export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const key = '@/card'
    const aliasKey = key
    const build = () => {
      const key = '@/alt'
      return [
        {
          find: aliasKey,
          replacement: new URL('../mocks/const-chain-stub.js', import.meta.url).pathname,
        },
      ]
    }
    return { ...config, resolve: { alias: build() } }
  },
}
