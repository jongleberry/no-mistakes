const fetch = globalThis.fetch.bind(globalThis)
export const run = () => fetch('/api/items', { method: 'POST' })
