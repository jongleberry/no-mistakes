let path = './leaf'
const alias = path
path = process.env.MODULE!
await import(path)
await import(alias)
await import('./leaf')
