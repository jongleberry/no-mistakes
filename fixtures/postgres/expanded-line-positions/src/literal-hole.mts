import type { TxQuery } from '@db/client'

export function literalHole(query: TxQuery) {
  // The newlines are escapes, all written on line 5.
  return query(`SELECT id FROM rooms ${'\nORDER BY id\nOFFSET 5'}`)
}
