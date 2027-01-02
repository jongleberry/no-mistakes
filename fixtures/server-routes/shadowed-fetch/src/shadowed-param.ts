export const shadowedParam = (fetch: (url: string, init?: unknown) => unknown) =>
  fetch('/api/items', { method: 'POST' })
