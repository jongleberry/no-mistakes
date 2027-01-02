export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const key = '@/card'
    const aliases = [
      { find: key, replacement: new URL('../mocks/array-stub.js', import.meta.url).pathname },
    ]
    const build = () => {
      const key = '@/alt'
      return aliases
    }
    return { ...config, resolve: { alias: build() } }
  },
}
