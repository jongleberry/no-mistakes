import { fileURLToPath } from 'node:url'

function buildCards() {
  return [
    {
      find: '@/components/Card',
      replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
    },
  ]
}

const buildBanners = () => [
  {
    find: '@/components/Banner',
    replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
  },
]

export default {
  framework: '@storybook/react-vite',
  stories: ['../src/**/*.stories.tsx'],
  viteFinal(config: { resolve?: { alias?: unknown[] } }) {
    return {
      ...config,
      resolve: {
        ...config.resolve,
        alias: [...buildCards(), ...buildBanners()],
      },
    }
  },
}
