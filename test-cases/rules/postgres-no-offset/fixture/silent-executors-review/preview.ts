import { beginTransaction, beginReplicaTransaction } from './sql-preview'
import { beginTransaction as start } from './db'

export async function preview(replica: boolean) {
  const render = replica ? await beginReplicaTransaction() : await beginTransaction()
  render('SELECT id FROM posts OFFSET 1')
  const primary = await beginTransaction()
  const secondary = await beginReplicaTransaction()
  const format = replica ? secondary : primary
  format('SELECT id FROM posts OFFSET 2')
  const mixed = replica ? secondary : await start()
  await mixed('SELECT id FROM posts OFFSET 3')
}
