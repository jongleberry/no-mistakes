import { fileURLToPath } from 'node:url'

const cardStub = fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url))
const bannerStub = fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url))

declare function customPlugin(options: { fallback: string }): unknown

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal: (config: { plugins?: unknown[]; resolve?: { alias?: unknown[] } }) => ({
    ...config,
    plugins: [...(config.plugins ?? []), customPlugin({ fallback: bannerStub })],
    resolve: {
      ...config.resolve,
      alias: [
        { find: '@/components/Card', replacement: cardStub },
        { find: /^@\/components\/Panel$/i, replacement: cardStub },
        { find: '@/components/Banner', replacement: bannerStub },
      ],
    },
  }),
}
