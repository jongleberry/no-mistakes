import type { TxQuery } from '@db/client'

// Two locks of different strength in one constant are two locks.
const MIXED = `
WITH a AS (
  SELECT id FROM rooms
  FOR UPDATE
), b AS (
  SELECT id FROM beds
  FOR SHARE
)`

export function lockMixed(query: TxQuery) {
  return query(`${MIXED} SELECT 1`)
}
