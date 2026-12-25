import type { TxQuery } from '@db/client'

const EMPTY = `
TRUNCATE rooms;
TRUNCATE rooms`

export function emptyTwice(query: TxQuery) {
  return query(`${EMPTY}`)
}
