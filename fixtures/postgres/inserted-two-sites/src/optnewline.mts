import type { TxQuery } from '@db/client'

const ONE = `SELECT id FROM r FOR UPDATE`
const FIRST = `SELECT 2;
`

// One lock. With the optional part it is on the second line of inserted text,
// and without it on the first.
export function optnewline(query: TxQuery, on: boolean) {
  return query(`${on ? FIRST : ''} ${ONE}`)
}
