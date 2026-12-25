import type { TxQuery } from '@db/client'

const LOCAL = `
WHERE id > 0
  AND archived IS NULL
  AND deleted IS NULL`

// OFFSET is written in the template, on line 12.
export function afterHole(query: TxQuery) {
  return query(`SELECT id FROM rooms ${LOCAL}
    ORDER BY id
    OFFSET 5`)
}
