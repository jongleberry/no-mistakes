import type { TxQuery } from '@db/client'

const PAGE = `
ORDER BY id
OFFSET 5`

export function conditionalHole(query: TxQuery, paged: boolean) {
  // The hole is on line 10.
  return query(
    `SELECT id FROM rooms ${paged ? PAGE : ''}`,
  )
}
