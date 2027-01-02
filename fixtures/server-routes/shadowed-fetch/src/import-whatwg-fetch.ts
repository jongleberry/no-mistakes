import { fetch } from 'whatwg-fetch'
export const run = () => fetch('/api/items', { method: 'POST' })
