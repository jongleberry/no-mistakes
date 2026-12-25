import type { TxQuery } from '@db/client'

const LOCKED = `
WITH a AS (
  SELECT id FROM rooms
  FOR UPDATE
), b AS (
  SELECT id FROM beds
  FOR UPDATE
)`

export function lockBoth(query: TxQuery) {
  return query(`${LOCKED} SELECT 1`)
}
