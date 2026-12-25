import type { TransactionQuery } from '@db'
export async function outside(query: TransactionQuery) {
  return query("SELECT id FROM external_rows FOR UPDATE")
}
