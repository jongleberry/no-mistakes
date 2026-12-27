import * as mod from './other'

export function outer() {
  return new mod.Errors.Failure()
}

export async function shadow() {
  const mod = await import('./source')
  return new mod.Errors.Failure()
}

export async function local() {
  const lib = await import('./source')
  return new lib.Errors.Failure()
}

export async function asserted() {
  const { shade } = (await import('./source')) as typeof import('./source')
  return shade()
}

export async function grouped() {
  const { shade } = await (import('./source'))
  return shade()
}

export async function computed(path: string) {
  const { shade } = await (import(path))
  return shade()
}

export async function computedConstructor(path: string) {
  const mod = await import(path)
  return new mod.Errors.Failure()
}
