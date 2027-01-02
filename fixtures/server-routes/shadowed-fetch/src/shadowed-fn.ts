export const shadowedFn = () => {
  function fetch(_url: string, _init?: unknown) {
    return { ok: true }
  }
  return fetch('/api/items', { method: 'POST' })
}
