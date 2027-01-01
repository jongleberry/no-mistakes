export const client = { get: (path: string) => fetch(path) }
export const send = (path: string) => fetch(path, { method: 'POST' })
export const request = (method: string, path: string) => fetch(path, { method })
