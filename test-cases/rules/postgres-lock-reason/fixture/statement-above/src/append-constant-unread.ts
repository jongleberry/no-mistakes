import { query } from '@app/db'
import sql from 'sql-template-strings'
import { baseSql } from './base'
import { SHARED_LOCK } from './fragments'

const LOCK = sql` FOR UPDATE`
const TEXT = ' FOR SHARE'

function statement(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return baseSql(id).append(LOCK)
}
export const inBuilder = (id: string) => query(statement(id))

export async function importedConstant(id: string) {
  const built = sql`SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  built.append(SHARED_LOCK)
  return query(built)
}

export async function moduleFragment(id: string) {
  const built = sql`SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  built.append(LOCK)
  return query(built)
}

export async function importedBuilder(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  const statement = baseSql(id).append(TEXT)
  return query(statement)
}
