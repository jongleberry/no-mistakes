import * as mod from 'node:fs'

export async function before() {
  function early() { return shade(1) }
  early()
  const { shade } = await import('./source')
}

export async function after() {
  function deferred() { return shade(2) }
  const { shade } = await import('./source')
  return deferred()
}

export async function local() {
  const mod = await import('./source')
  return mod.promises.readFile('x')
}

export function external() {
  return mod.promises.readFile('x')
}
