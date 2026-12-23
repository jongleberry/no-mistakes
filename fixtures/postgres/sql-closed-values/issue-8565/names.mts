import type { TransactionQuery } from '@data-stores/psql'
const names = ['cats','dogs'] as const
export async function remove(query: TransactionQuery, position: number, id: string) {
  const table = names[position]
  if (table) await query(`SELECT id FROM ${table} WHERE id = $1::uuid`, [id])
}
