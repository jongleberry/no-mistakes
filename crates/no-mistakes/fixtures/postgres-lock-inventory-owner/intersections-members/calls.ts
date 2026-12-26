import { write, type QueryOptions, type TransactionQuery } from '@db/psql'
import sql from 'sql-template-strings'

export async function direct(id: string, options: QueryOptions & { query: TransactionQuery }) {
  const run = options.query ?? write
  await run(sql`/* q */ SELECT id FROM widgets WHERE id = ${id} FOR UPDATE`)
}

export function outer(id: string, options: QueryOptions) {
  return async function inner(options: QueryOptions & { query: TransactionQuery }) {
    const run = options.query ?? write
    await run(sql`/* q */ SELECT id FROM widgets WHERE id = ${id} FOR UPDATE`)
  }
}

export function overridden(options: QueryOptions & { write: (text: string) => void }) {
  const run = options.write ?? write
  run('SELECT id FROM widgets FOR UPDATE')
}
