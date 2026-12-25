import type { TxQuery } from '@db/client'

// The separator has line breaks of its own, and is written in the `join`.
export function pushedSeparator(query: TxQuery, owned: boolean) {
  const filters = ['id > 1']
  if (owned) {
    filters.push('owner IS NOT NULL')
  }
  return query(
    `SELECT id FROM rooms WHERE ${filters.join('\nOR id IN (SELECT id FROM rooms OFFSET 5)\nOR ')}`,
  )
}

export function declaredSeparator(query: TxQuery, owned: boolean) {
  const filters = ['id > 1', 'name IS NOT NULL']
  if (owned) {
    filters.push('owner IS NOT NULL')
  }
  return query(
    `SELECT id FROM rooms WHERE ${filters.join('\nOR id IN (SELECT id FROM rooms OFFSET 5)\nOR ')}`,
  )
}

export function pushedSeparatorQuiet(query: TxQuery, owned: boolean) {
  const filters = ['id > 1']
  if (owned) {
    filters.push('owner IS NOT NULL')
  }
  return query(
    `SELECT id FROM rooms WHERE ${filters.join('\nOR id IN (SELECT id FROM rooms ORDER BY id)\nOR ')}`,
  )
}
