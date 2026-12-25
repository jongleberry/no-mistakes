import { beginTransaction, type TransactionQuery } from '@db'
async function strictLock(query: TransactionQuery, id: string) {
  return query("SELECT id FROM keys WHERE id = $1 FOR UPDATE", [id])
}
async function looseLock(query: TransactionQuery, id: string) {
  const { rows } = await query("SELECT id FROM loose WHERE id = $1 FOR UPDATE", [id])
  return rows[0]
}
export async function one(id: string) {
  await using tx = await beginTransaction()
  await strictLock(tx, id)
  await looseLock(tx, id)
}
export async function two(id: string) {
  await using tx = await beginTransaction()
  await strictLock(tx, id)
  await looseLock(tx, id)
}
