import { fileURLToPath } from 'node:url'

export const sharedAliases = [
  {
    find: '@/components/Card',
    replacement: fileURLToPath(new URL('../mocks/card-stub.tsx', import.meta.url)),
  },
]
