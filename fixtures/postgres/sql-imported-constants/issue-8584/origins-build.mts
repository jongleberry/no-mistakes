let reassigned = ['cat', 'dog'] as const
const mutated = ['cat', 'dog'] as const
;(mutated as unknown as string[]).push('eel')
declare const more: string[]
const spread = ['cat', ...more] as const
declare function load(): readonly string[]
const loaded = load()
export function buildLet() {
  const text = `SELECT * FROM (${reassigned.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
export function buildMutated() {
  const text = `SELECT * FROM (${mutated.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
export function buildSpread() {
  const text = `SELECT * FROM (${spread.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
export function buildLoaded() {
  const text = `SELECT * FROM (${loaded.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
export function buildParameter(subjects: string[]) {
  const text = `SELECT * FROM (${subjects.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
const tables = ['cat', 'dog'] as const
export function buildShadowedByParameter(tables: string[]) {
  const text = `SELECT * FROM (${tables.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
export function buildShadowedByLocal() {
  const tables = load()
  const text = `SELECT * FROM (${tables.map((s) => `SELECT id FROM ${s}`).join(' UNION ALL ')}) q`
  return { text, values: [] }
}
