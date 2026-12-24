import { query } from '@app/db'
import sql from 'sql-template-strings'
import { baseSql } from './base'

const TEXT = ' FOR SHARE'
// lock-reason: prevents: double refund; writer: refund worker
const EXPLAINED = sql` FOR UPDATE`

function localSql(id: string) {
  return sql`SELECT id FROM refunds WHERE id = ${id}`
}

export async function onImported(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return query(baseSql(id).append(TEXT))
}

export async function onDeclared(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  const statement = localSql(id).append(TEXT)
  return query(statement)
}

export async function onLaterLine(id: string) {
  const statement = sql`SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  statement.append(TEXT)
  return query(statement)
}

export async function onFragment(id: string) {
  const lock = sql` FOR UPDATE`
  const statement = sql`SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  statement.append(lock)
  return query(statement)
}

export async function aboveTheConstant(id: string) {
  const statement = sql`SELECT id FROM refunds WHERE id = ${id}`
  statement.append(EXPLAINED)
  return query(statement)
}
