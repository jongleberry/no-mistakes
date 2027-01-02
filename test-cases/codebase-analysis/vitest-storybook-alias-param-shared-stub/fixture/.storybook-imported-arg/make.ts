import path from 'node:path'

export function make(key: string) {
  return [{ find: key, replacement: path.resolve(__dirname, '../mocks/imported-arg-stub.js') }]
}
