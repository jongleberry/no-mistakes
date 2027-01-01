import { Pool } from 'pg'
import { createPsql } from '@x/pg-kit'

export const shared = new Pool()
export const other = new Pool()
const psql = createPsql()

export async function beginTransaction(pool?: unknown) {
  return await psql.beginTransaction(pool)
}

export async function beginBoundedTransaction(limit: number, pool?: unknown) {
  return await psql.beginBoundedTransaction(limit, pool)
}
