import type { TxQuery } from '@db/client'

const LEFT = `
SELECT id FROM l OFFSET 1 FOR UPDATE;
SELECT id FROM l OFFSET 1 FOR UPDATE`
const RIGHT = `
SELECT id FROM r OFFSET 1 FOR UPDATE;
SELECT id FROM r OFFSET 1 FOR UPDATE`

export function lockSide(query: TxQuery, left: boolean) {
  return query(`SELECT 1; ${left ? LEFT : RIGHT}`)
}
