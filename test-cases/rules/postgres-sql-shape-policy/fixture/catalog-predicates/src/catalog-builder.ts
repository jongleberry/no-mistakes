import { sql } from '@example/db'
import { query } from '@data-stores/psql'
import { labelSelect } from './catalog-helper.js'

export const buildStatement = () => sql`SELECT id FROM events WHERE user_id = $1 OR item_id = $1`
export const buildAdvisory = () => sql`SELECT recorded_at FROM labels WHERE recorded_at IS NULL OR recorded_at = $1`

export function caller() {
  query(labelSelect())
}

export function suppressed() {
  // no-mistakes-disable-next-line postgres-sql-shape-policy
  query(sql`SELECT amount FROM labels
    WHERE amount IS NULL OR amount = $1`)
}

export function unsuppressed() {
  query(sql`SELECT recorded_at FROM labels
    WHERE recorded_at IS NULL OR recorded_at = $1`)
}
