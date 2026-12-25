import { beginTransaction, type TransactionQuery } from '@db'
import { outside } from '../outside'
async function untyped(query) {
  return query("SELECT id FROM local_rows FOR UPDATE")
}
async function typed(query: TransactionQuery) {
  return query("SELECT id FROM keys FOR UPDATE")
}
async function forward(query) {
  return typed(query)
}
async function dynamic(query: TransactionQuery, sql: string) {
  return query(sql)
}
export async function run(sql: string) {
  await using tx = await beginTransaction()
  await untyped(tx)
  await untyped(tx)
  await outside(tx)
  await outside(tx)
  await forward(tx)
  await dynamic(tx, sql)
}
