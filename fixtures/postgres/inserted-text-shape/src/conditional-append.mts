import type { TxQuery } from '@db/client'
import sql from 'sql-template-strings'

// The banned call and both NOT IN are below the first line of the constant.
const FRAGMENT = sql`
  AND active
  AND pg_sleep(1) IS NOT NULL
  AND id NOT IN (SELECT room_id FROM bookings)
  AND id NOT IN (SELECT room_id FROM closures)`

// All three are reported at the append on line 14, each NOT IN on its own.
export async function conditionalAppend(query: TxQuery, on: boolean) {
  const statement = sql`SELECT id FROM rooms WHERE free`
  if (on) statement.append(FRAGMENT)
  return query(statement)
}

// This SQL is written at the append, so the finding is on its own line, 24.
export async function inlineAppend(query: TxQuery, on: boolean) {
  const statement = sql`SELECT id FROM rooms WHERE free`
  if (on) {
    statement.append(sql`
      AND active
      AND id NOT IN (SELECT room_id FROM bookings)`)
  }
  return query(statement)
}

// The comment above the append covers what the constant inserts.
export async function disabledAppend(query: TxQuery, on: boolean) {
  const statement = sql`SELECT id FROM rooms WHERE free`
  // no-mistakes-disable-next-line postgres-sql-shape-policy: reviewed
  if (on) statement.append(FRAGMENT)
  return query(statement)
}
