export function callRegistry(registry: { require: (name: string) => unknown }) {
  return registry.require('nock')
}
