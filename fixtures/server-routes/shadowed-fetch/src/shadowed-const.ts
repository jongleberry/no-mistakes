export const shadowedConst = () => {
  const fetch = async (_url: string, _init?: unknown) => ({ ok: true })
  return fetch('/api/items', { method: 'POST' })
}
