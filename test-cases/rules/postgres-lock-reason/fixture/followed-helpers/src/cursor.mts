import type { TransactionQuery } from '@app/db'

export async function updateCursor(id: string, query: TransactionQuery) {
  await query('UPDATE cursors SET position = position + 1 WHERE id = $1', [id])
}

export async function chainCursor(id: string, query: TransactionQuery) {
  await updateCursor(id, query)
}

export const touchArrow = async (id: string, query: TransactionQuery) => {
  await query('UPDATE cursors SET touched = true WHERE id = $1', [id])
}

export async function ignoreTransaction(id: string, _query: TransactionQuery) {
  console.log(id)
}
