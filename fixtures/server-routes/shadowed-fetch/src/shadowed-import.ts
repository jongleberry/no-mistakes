import { fetch } from './custom-fetch'
export const shadowedImport = () => fetch('/api/items', { method: 'POST' })
