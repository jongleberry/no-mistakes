import type { TxQuery } from '@db/client'

// OFFSET is in the constant. The finding belongs to the hole on line 10.
const LOCAL = `
ORDER BY id
OFFSET 5`

export function localHole(query: TxQuery) {
  return query(
    `SELECT id FROM rooms ${LOCAL}`,
  )
}
