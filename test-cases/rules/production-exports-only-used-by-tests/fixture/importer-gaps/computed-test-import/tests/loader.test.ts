import { value } from '../src/index'

export async function loadEntry(name: string, dynamicPath: string) {
  const byTemplate = await import(`./entries/${name}.mts`)
  const byVar = await import(dynamicPath)
  const missing = await import('./missing.mts')
  return { value, byTemplate, byVar, missing }
}
