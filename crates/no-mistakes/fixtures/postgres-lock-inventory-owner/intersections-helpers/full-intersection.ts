import { write, type QueryOptions, type TransactionQuery } from './db'
import sql from 'sql-template-strings'
type Options = QueryOptions & { force?: boolean } & ({ quiet: true } | { quiet?: false; query?: never })
export const save = async (id: string, { quiet = false, ...rest }: Options = {}) => {
  async function inner(options: QueryOptions & { query: TransactionQuery }) {
    if (changed) {
      await validate(id, options)
      const query = options.query!
      await prepare(id, query)
      if (hasImage) {
        const imageQuery = options.query ?? write
        assertTransaction(imageQuery)
        const { rows } = await imageQuery<{ id: string }>(sql`/* q */ SELECT id FROM widgets WHERE id = ${id} FOR UPDATE`)
        await place(id, imageQuery)
      }
    }
  }
}
