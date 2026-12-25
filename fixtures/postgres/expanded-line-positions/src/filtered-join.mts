import type { TxQuery } from '@db/client'

const COLUMNS = ['name', 'owner'] as const

export function filteredJoin(query: TxQuery, skip?: 'name' | 'owner') {
  const kept = COLUMNS.filter(column => column !== skip)
  // The separator has line breaks of its own, and `OFFSET` is on line 9.
  return query(
    `SELECT id FROM rooms WHERE ${kept.map(column => `${column} IS NULL`).join('\nOR id IN (SELECT id FROM rooms OFFSET 5)\nOR ')}`,
  )
}
