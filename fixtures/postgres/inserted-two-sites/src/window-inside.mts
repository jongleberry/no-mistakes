import type { TxQuery } from '@db/client'

// Each lock is one SQL line below its reason.
const WITHIN = `
-- lock-reason: prevents: double booking; writer: desk allocator
SELECT id FROM desks FOR UPDATE`

const BARE = `SELECT id FROM chairs FOR UPDATE`

const TRAILING = `WHERE free
-- lock-reason: prevents: double booking; writer: lamp allocator`

export function lockWithin(query: TxQuery) {
  return query(`${WITHIN}`)
}

export function lockBelowTemplate(query: TxQuery) {
  return query(`
    -- lock-reason: prevents: double booking; writer: chair allocator
    ${BARE}`)
}

export function lockBelowConstant(query: TxQuery) {
  return query(`SELECT id FROM lamps ${TRAILING}
    FOR UPDATE`)
}
