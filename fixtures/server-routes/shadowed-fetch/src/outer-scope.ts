export function outerAfterInnerShadow() {
  {
    const fetch = (_url: string, _init?: unknown) => ({ ok: true })
    fetch('/api/items', { method: 'POST' })
  }
  return fetch('/api/items', { method: 'POST' })
}
