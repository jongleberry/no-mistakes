const path = './leaf'
export function load(path: string) {
  return import(path)
}
await import('./leaf')
