import type { TransactionQuery } from '@data-stores/psql'
import { names } from './lists.mts'
export async function remove(query: TransactionQuery, position: number, id: string) {
  const table = names[position]
  if (table) await query(`SELECT id FROM ${table} WHERE id = $1::uuid`, [id])
}

export function describe(position: number) {
  const table = names[position]
  if (!table) return
  const fields = columns[table]
  display(fields, table)
}
