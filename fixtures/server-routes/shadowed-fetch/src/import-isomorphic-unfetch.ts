import fetch from 'isomorphic-unfetch'
export const run = () => fetch('/api/items', { method: 'POST' })
