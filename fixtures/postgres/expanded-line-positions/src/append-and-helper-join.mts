import type { TxQuery } from '@db/client'
import sql from 'sql-template-strings'

const PARTS = [
  'FROM rooms',
  'OFFSET 5',
] as const

const QUIET_PARTS = [
  'FROM rooms',
  'ORDER BY id',
] as const

function buildJoined() {
  const statement = sql`SELECT id\n`
  statement.append(PARTS.join('\n'))
  return statement
}

function buildQuietJoined() {
  const statement = sql`SELECT id\n`
  statement.append(QUIET_PARTS.join('\n'))
  return statement
}

export function appendJoin(query: TxQuery) {
  const statement = sql`SELECT id\n`
  statement.append(PARTS.join('\n'))
  return query(statement)
}

export function appendJoinQuiet(query: TxQuery) {
  const statement = sql`SELECT id\n`
  statement.append(QUIET_PARTS.join('\n'))
  return query(statement)
}

export function helperJoin(query: TxQuery) {
  return query(buildJoined())
}

export function helperJoinQuiet(query: TxQuery) {
  return query(buildQuietJoined())
}
