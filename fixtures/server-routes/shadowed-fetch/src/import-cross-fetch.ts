import fetch from 'cross-fetch'
export const run = () => fetch('/api/items', { method: 'POST' })
