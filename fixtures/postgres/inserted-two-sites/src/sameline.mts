import type { TxQuery } from '@db/client'

const ONE = `
SELECT id FROM r OFFSET 1 FOR UPDATE`

export function lockOnOneLine(query: TxQuery) {
  return query(`SELECT 1; ${ONE}; ${ONE}`)
}
