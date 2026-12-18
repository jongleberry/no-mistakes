import { beginTransaction, beginReplicaTransaction } from './db'

function primary() { return beginTransaction() }
function secondary() { return beginReplicaTransaction() }

export async function wrappers(flag: boolean, custom: (text: string) => string) {
  const run = flag ? await primary() : await secondary()
  run('SELECT id FROM wrappers OFFSET 1')
  const mixed = flag ? await primary() : custom
  mixed('SELECT id FROM mixed OFFSET 1')
}

export async function shadowed(primary: () => unknown, flag: boolean) {
  const run = flag ? await primary() : await secondary()
  run('SELECT id FROM shadowed OFFSET 1')
}
