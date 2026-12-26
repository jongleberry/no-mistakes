import { db, query as defaultQuery, sql, type TransactionQuery } from '@app/db'

export interface LedgerOptions {
  query?: TransactionQuery
  expectedId?: string
  capture?: boolean
}

export async function loadAccount(
  id: string,
  options: LedgerOptions = {},
): Promise<{ id: string } | null> {
  const q = options.query ?? defaultQuery
  await q(sql`SELECT id FROM ledgers WHERE id = ${id}`)
  return { id }
}

export async function loadAccountViaDb(
  id: string,
  options: LedgerOptions = {},
): Promise<{ id: string } | null> {
  const q = options.query ?? db.query
  await q(sql`SELECT id FROM ledgers WHERE id = ${id}`)
  return { id }
}

export async function loadAccountTernary(
  id: string,
  options: LedgerOptions = {},
): Promise<{ id: string } | null> {
  const q = options.query ? options.query : defaultQuery
  await q(sql`SELECT id FROM ledgers WHERE id = ${id}`)
  return { id }
}

export async function loadAccountNegatedTernary(
  id: string,
  options: LedgerOptions = {},
): Promise<{ id: string } | null> {
  const q = !options.query ? defaultQuery : options.query
  await q(sql`SELECT id FROM ledgers WHERE id = ${id}`)
  return { id }
}
