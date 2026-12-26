import { write, type QueryOptions } from '@db/psql'
import sql from 'sql-template-strings'

export async function f(id: string, options: QueryOptions & { signedAt?: Date } = {}) {
  const run = options.query ?? write
  return run(sql`/* q */ SELECT id FROM widgets WHERE id = ${id} FOR UPDATE`)
}
