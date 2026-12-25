import type { TxQuery } from '@db/client'

const WHERE = `
WHERE x = 1`

// One lock. The optional blank lines put the reason out of reach in one
// reading and leave it in reach in the other, which is one lock still.
export function optbetween(query: TxQuery, on: boolean) {
  return query(`SELECT id FROM r ${WHERE}
    -- lock-reason: prevents: a; writer: b
    ${on ? '\n\n' : ''}FOR UPDATE`)
}
