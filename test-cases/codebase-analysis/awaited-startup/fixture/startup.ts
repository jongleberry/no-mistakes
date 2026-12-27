const { shade: asserted } = (await import('./source')) as typeof import('./source')
const { shade: grouped } = await (import('./source'))
asserted()
grouped()
