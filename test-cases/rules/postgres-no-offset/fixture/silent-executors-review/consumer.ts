import type { Options } from './options'
import { beginTransaction, beginReplicaTransaction } from './provider'
import { beginTransaction as format } from './sql-preview'

export async function consumer(flag: boolean) {
  const run = flag ? await beginTransaction() : await beginReplicaTransaction()
  run('SELECT id FROM forwarded OFFSET 1')
  const mixed = flag ? await format() : await beginReplicaTransaction()
  mixed('SELECT id FROM incomplete OFFSET 1')
}

export async function partial(options: Options, flag: boolean) {
  const run = flag ? options?.query : await format()
  run('SELECT id FROM partial OFFSET 1')
}
