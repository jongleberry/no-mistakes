import fetch from 'isomorphic-fetch'
export const run = () => fetch('/api/items', { method: 'POST' })
