import { beginTransaction } from '@data-stores/psql'
import type { QueryOptions, TransactionQuery } from '@data-stores/psql/types'
import sql from 'sql-template-strings'
import { place } from './other.mts'

export async function f(id: string) {
  async function inner(options: QueryOptions & { query: TransactionQuery }) {
    await place(options)
    const q: TransactionQuery = options.query
    await q<{ id: string }>(sql`/* a */ SELECT id FROM topics WHERE id = ${id} FOR UPDATE`)
    place(q)
    await place(options)
  }
  await using query = await beginTransaction()
  await inner({ query })
}
