import { beginTransaction, beginReplicaTransaction } from './db'

export async function relative(replica: boolean) {
  await using run = replica ? await beginReplicaTransaction() : await beginTransaction()
  await run('SELECT id FROM posts OFFSET 1')
}

export async function aliases(replica: boolean) {
  const primary = await beginTransaction()
  const secondary = await beginReplicaTransaction()
  const run = replica ? secondary : primary
  await run('SELECT id FROM aliases OFFSET 1')
}
