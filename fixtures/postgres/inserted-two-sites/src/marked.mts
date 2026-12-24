import type { TxQuery } from '@db/client'

// Each lock keeps its own reason, though both are reported on one line.
const MARKED = `
-- lock-reason: prevents: double booking; writer: room allocator
SELECT id FROM rooms FOR UPDATE;
-- lock-reason: prevents: double booking; writer: bed allocator
SELECT id FROM beds FOR UPDATE`

export function lockMarked(query: TxQuery) {
  return query(`${MARKED}`)
}
