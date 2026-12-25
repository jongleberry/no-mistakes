import { query } from '@example/db'
import sql from 'sql-template-strings'

export async function queries(id: string, filter: string, statement: string) {
  // Read in full, and does not parse.
  await query('SELECT id FROM accounts WHERE')
  await query(sql`SELECT id FROM accounts WHERE id = ${id} AND`)
  // Read in part: it may parse at run time.
  await query(`SELECT id FROM accounts WHERE id = 1 ${filter}`)
  // The first statement was read in full and does not parse. The second was read in part.
  await query(`SELECT id FROM accounts WHERE; SELECT id FROM accounts ${filter}`)
  // Not read.
  await query(statement)
}
