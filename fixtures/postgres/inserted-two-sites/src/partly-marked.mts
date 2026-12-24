import type { TxQuery } from '@db/client'

// The reason covers the second lock only, not the one written above it.
const PARTLY = `
SELECT id FROM desks FOR UPDATE;
-- lock-reason: category: ux
SELECT id FROM lamps FOR UPDATE`

export function lockPartly(query: TxQuery) {
  return query(`${PARTLY}`)
}
