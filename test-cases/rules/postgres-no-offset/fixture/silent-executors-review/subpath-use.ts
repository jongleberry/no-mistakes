import { beginTransaction, beginReplicaTransaction } from './subpath'

export async function subpath(flag: boolean) {
  const run = flag ? await beginTransaction() : await beginReplicaTransaction()
  run('SELECT id FROM subpath OFFSET 1')
}
