import type { TxQuery } from '@db/client'

// Each lock is several SQL lines below the reason, on a neighbouring line of
// this file.
const AHEAD = `
-- lock-reason: prevents: double booking; writer: room allocator
SELECT pg_advisory_lock(1);
SELECT 1;
SELECT 2;
SELECT 3;`

const AFTER = `
SELECT 1;
SELECT 2;
SELECT pg_advisory_lock(3)`

export function lockAfterConstant(query: TxQuery) {
  return query(`${AHEAD}
    SELECT pg_advisory_lock(2)`)
}

export function lockDeepInConstant(query: TxQuery) {
  return query(`
    -- lock-reason: prevents: double booking; writer: bed allocator
    SELECT 0; ${AFTER}`)
}
