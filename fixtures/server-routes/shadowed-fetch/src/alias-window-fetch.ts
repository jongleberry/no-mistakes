const fetch = window.fetch
export const run = () => fetch('/api/items', { method: 'POST' })
