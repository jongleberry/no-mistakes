const fetch = window.fetch.bind(window)
export const run = () => fetch('/api/items', { method: 'POST' })
