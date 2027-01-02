export const aliases = [
  {
    find: '@/card',
    replacement: new URL('../mocks/import-shadow-stub.js', import.meta.url).pathname,
  },
]
