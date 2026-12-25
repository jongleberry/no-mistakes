import type { TxQuery } from '@db/client'
import sql from 'sql-template-strings'

// OFFSET is written on line 7, two lines below the start of the fragment.
const FRAGMENT = sql`
  LIMIT 5
OFFSET 5`

export async function conditionalAppend(
  query: TxQuery,
  on: boolean,
) {
  const statement = sql`
    SELECT id
    FROM rooms
    ORDER BY id
  `

  // The append is on line 20.
  if (on) statement.append(FRAGMENT)
  return query(statement)
}
