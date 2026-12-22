import type { QueryExecutor } from 'db'

const config = { red: { enabled: true }, blue: { enabled: true } } as const
const tables = Object.keys(config).map(key => ({
  name: ['items', key].join('_'),
  enabled: config[key as keyof typeof config].enabled,
})).filter(item => item.enabled)

export function page(query: QueryExecutor, name: string, limit: number) {
  const table = tables.find(item => item.name === name)
  if (!table) throw new RangeError('unknown')
  return query(`SELECT id FROM retained_${table.name} ORDER BY id LIMIT $1`, [limit])
}

// Losing twin 1: mutated config
const mutatedConfig = { red: { enabled: true }, blue: { enabled: true } }
mutatedConfig.red.enabled = false
const mutatedTables = Object.keys(mutatedConfig).map(key => ({
  name: ['items', key].join('_'),
  enabled: mutatedConfig[key as keyof typeof mutatedConfig].enabled,
})).filter(item => item.enabled)

export function pageMutated(query: QueryExecutor, name: string, limit: number) {
  const table = mutatedTables.find(item => item.name === name)
  if (!table) throw new RangeError('unknown')
  return query(`SELECT id FROM retained_${table.name} ORDER BY id LIMIT $1`, [limit])
}

// Losing twin 2: exported config (mutable from outside)
export const exportedConfig = { red: { enabled: true } } as const
const exportedTables = Object.keys(exportedConfig).map(key => ({
  name: ['items', key].join('_'),
  enabled: exportedConfig[key as keyof typeof exportedConfig].enabled,
})).filter(item => item.enabled)

export function pageExported(query: QueryExecutor, name: string, limit: number) {
  const table = exportedTables.find(item => item.name === name)
  if (!table) throw new RangeError('unknown')
  return query(`SELECT id FROM retained_${table.name} ORDER BY id LIMIT $1`, [limit])
}

// Losing twin 3: reassigned let config
let letConfig = { red: { enabled: true } }
const letTables = Object.keys(letConfig).map(key => ({
  name: ['items', key].join('_'),
  enabled: letConfig[key as keyof typeof letConfig].enabled,
})).filter(item => item.enabled)

export function pageLet(query: QueryExecutor, name: string, limit: number) {
  const table = letTables.find(item => item.name === name)
  if (!table) throw new RangeError('unknown')
  return query(`SELECT id FROM retained_${table.name} ORDER BY id LIMIT $1`, [limit])
}

// Losing twin 4: config passed on to external helper
declare function observe(x: unknown): void
const escapedConfig = { red: { enabled: true } } as const
observe(escapedConfig)
const escapedTables = Object.keys(escapedConfig).map(key => ({
  name: ['items', key].join('_'),
  enabled: escapedConfig[key as keyof typeof escapedConfig].enabled,
})).filter(item => item.enabled)

export function pageEscaped(query: QueryExecutor, name: string, limit: number) {
  const table = escapedTables.find(item => item.name === name)
  if (!table) throw new RangeError('unknown')
  return query(`SELECT id FROM retained_${table.name} ORDER BY id LIMIT $1`, [limit])
}
