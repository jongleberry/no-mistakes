import { fileURLToPath } from 'node:url'

export const cardAliases = [
  {
    find: '@/components/Card',
    replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
  },
]

export const buildBannerAliases = () => [
  {
    find: '@/components/Banner',
    replacement: fileURLToPath(new URL('../mocks/banner-stub.tsx', import.meta.url)),
  },
]
