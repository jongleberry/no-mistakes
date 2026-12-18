import { beginTransaction, type TransactionQuery } from '@db/psql'

const TABLES = [
  { table: 'a_votes', entityColumn: 'a_id' },
  { table: 'b_votes', entityColumn: 'b_id' },
] as const

export async function probe(voteTable: string, id: string, borrowedQuery?: TransactionQuery) {
  const config = TABLES.find(c => c.table === voteTable)
  if (!config) throw new RangeError(`Unknown table: ${voteTable}`)
  const { table, entityColumn } = config
  const ownedQuery = await beginTransaction()
  const query = borrowedQuery ?? ownedQuery!                                    // ?? fallback plus a non-null assertion
  const args: (string | number)[] = [id]
  if (voteTable === 'a_votes') args.push(1)                                     // conditional bind pushed before the call
  const { rows } = await query<{ id: string }>(                                 // generic type argument on the call
    `/* probe */ SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1::uuid ORDER BY old.id LIMIT 10 OFFSET 1`,
    args,
  )
  if (ownedQuery) await ownedQuery.commit()
  return rows
}
