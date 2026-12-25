import type { TxQuery } from '@db/client'

const INNER = `
  AND archived IS NULL
  AND deleted IS NULL`
const OUTER = `
WHERE id > 0 ${INNER}
ORDER BY id`

export function nestedConstant(query: TxQuery) {
  return query(`SELECT id FROM rooms ${OUTER}
    OFFSET 5`)
}
