export async function load({ fetch }: { fetch: typeof globalThis.fetch }) {
  return fetch('/api/items', { method: 'POST' })
}
