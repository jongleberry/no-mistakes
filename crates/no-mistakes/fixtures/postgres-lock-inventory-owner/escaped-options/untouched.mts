import { beginTransaction, write } from '@data-stores/psql'
import type { QueryOptions, TransactionQuery } from '@data-stores/psql/types'
import sql from 'sql-template-strings'

export async function f(id: string) {
  async function inner(options: QueryOptions & { query: TransactionQuery }) {
    const q = options.query ?? write
    await q<{ id: string }>(sql`/* a */ SELECT id FROM topics WHERE id = ${id} FOR UPDATE`)
  }
  await using query = await beginTransaction()
  await inner({ query })
}
