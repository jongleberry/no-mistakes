import type { QueryExecutor } from 'db'

const Object = { keys: (_x: unknown) => ['red'] }
const config = { red: { enabled: true }, blue: { enabled: true } } as const
const tables = Object.keys(config).map(key => ({
  name: ['items', key].join('_'),
  enabled: config[key as keyof typeof config].enabled,
})).filter(item => item.enabled)

export function pageShadowed(query: QueryExecutor, name: string, limit: number) {
  const table = tables.find(item => item.name === name)
  if (!table) throw new RangeError('unknown')
  return query(`SELECT id FROM retained_${table.name} ORDER BY id LIMIT $1`, [limit])
}
