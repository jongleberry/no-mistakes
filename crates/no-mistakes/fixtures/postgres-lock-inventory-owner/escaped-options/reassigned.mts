import { beginTransaction, write } from '@data-stores/psql'
import type { QueryOptions, TransactionQuery } from '@data-stores/psql/types'
import sql from 'sql-template-strings'
import { place } from './other.mts'

export async function f(id: string, other: TransactionQuery) {
  async function inner(options: QueryOptions & { query: TransactionQuery }) {
    await place(options)
    options.query = other
    const q = options.query ?? write
    await q<{ id: string }>(sql`/* a */ SELECT id FROM topics WHERE id = ${id} FOR UPDATE`)
  }
  await using query = await beginTransaction()
  await inner({ query })
}
