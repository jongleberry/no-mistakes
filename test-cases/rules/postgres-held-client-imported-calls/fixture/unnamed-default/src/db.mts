import { Pool } from 'pg'
import { createPsql } from '@x/pg-kit'

export const replica = new Pool()
const psql = createPsql()

export async function beginTransaction(pool?: unknown) {
  return await psql.beginTransaction(pool)
}
