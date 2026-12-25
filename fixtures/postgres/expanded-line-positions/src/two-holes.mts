import type { TxQuery } from '@db/client'

const WHERE = `
WHERE id > 0
  AND archived IS NULL`
const ORDER = `
ORDER BY id
  , name`

export function twoHoles(query: TxQuery) {
  return query(`SELECT id FROM rooms
    ${WHERE}
    ${ORDER}
    OFFSET 5`)
}
