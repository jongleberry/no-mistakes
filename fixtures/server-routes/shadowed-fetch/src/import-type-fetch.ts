import type { fetch } from './custom-fetch'
export const run = () => fetch('/api/items', { method: 'POST' })
