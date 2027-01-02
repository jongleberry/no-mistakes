export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    const key = '@/card'
    const inner = () => [
      { find: key, replacement: new URL('../mocks/nested-fn-stub.js', import.meta.url).pathname },
    ]
    const outer = () => {
      const key = '@/alt'
      return inner()
    }
    return { ...config, resolve: { alias: outer() } }
  },
}
