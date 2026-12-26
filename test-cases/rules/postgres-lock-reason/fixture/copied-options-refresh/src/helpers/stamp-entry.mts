import { sql, type TransactionQuery } from '@app/db'

export async function stampEntry(query: TransactionQuery, id: string) {
  await query(sql`UPDATE ledgers SET stamped = true WHERE id = ${id}`)
}

export async function stampEntryMethod(query: TransactionQuery, id: string) {
  await query.query(sql`UPDATE ledgers SET stamped = true WHERE id = ${id}`)
}
