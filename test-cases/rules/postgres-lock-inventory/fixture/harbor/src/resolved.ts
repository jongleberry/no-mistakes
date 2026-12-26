import { write } from '@harbor/db'
import { check } from './validate'
import sql, { type SQLStatement } from 'sql-template-strings'

function wrap(x: SQLStatement | string) {
  return sql`(`.append(x).append(sql`)`)
}

function fragment(name: string) {
  check(name)
  return sql`(`.append(wrap(sql`TRUE`)).append(sql`)`)
}

export async function example() {
  const q = sql`SELECT id FROM berths WHERE `
  q.append(fragment('a')).append(sql` FOR UPDATE`)
  await write(q)
}
