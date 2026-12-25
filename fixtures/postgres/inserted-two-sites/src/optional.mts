import type { TxQuery } from '@db/client'

// An optional part elsewhere in the query does not join the two locks.
const PAIR = `
  a AS (SELECT id FROM a FOR UPDATE),
  b AS (SELECT id FROM b FOR UPDATE)`

export function lockPair(query: TxQuery, first: boolean) {
  return query(`WITH ${PAIR} SELECT * FROM a, b ${first ? 'LIMIT 1' : ''}`)
}
