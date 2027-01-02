const key = '@/card'

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: Record<string, unknown>) {
    let key = (globalThis as { __KEY__?: string }).__KEY__ ?? '@/other'
    return {
      ...config,
      resolve: {
        alias: [
          {
            find: key,
            replacement: new URL('../mocks/let-stub.js', import.meta.url).pathname,
          },
        ],
      },
    }
  },
}
