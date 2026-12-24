import { query } from '@app/db'
import sql from 'sql-template-strings'

const TEXT = ' FOR SHARE'
const OPEN = sql` AND settled_at IS NULL`

export async function reasonAboveAnotherAppend(id: string) {
  const lock = sql` FOR UPDATE`
  const statement = sql`SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  statement.append(OPEN)
  statement.append(lock)
  return query(statement)
}

export async function reasonInAnotherFunction(id: string) {
  const statement = sql`SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  statement.append(TEXT)
  return query(statement)
}

export async function noReason(id: string) {
  const statement = sql`SELECT id FROM refunds WHERE id = ${id}`
  statement.append(TEXT)
  return query(statement)
}
