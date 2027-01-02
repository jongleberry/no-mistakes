import sql from 'sql-template-strings'
import { query } from 'db'
import { pick as table } from './names.mts'

export function count(key: string) {
  const name = table(key)
  query(sql`SELECT count(*) FROM `.append(name))
}
