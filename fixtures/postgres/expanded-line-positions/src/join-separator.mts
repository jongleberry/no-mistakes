import type { TxQuery } from '@db/client'

const COLUMNS = ['id', 'name', 'price'] as const
const SELECTED = COLUMNS.join(',\n')

export function joinSeparator(query: TxQuery) {
  return query(`SELECT ${SELECTED}
    FROM rooms
    OFFSET 5`)
}
