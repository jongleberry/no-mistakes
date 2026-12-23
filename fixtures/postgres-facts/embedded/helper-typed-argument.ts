import { query } from '@example/db'

type Prefix = 'cats' | 'dogs'

function select(prefix: Prefix) {
  return `SELECT id FROM ${prefix}_batches`
}

export async function typed(prefix: Prefix) {
  await query(select(prefix))
}

export async function chosen(admin: boolean) {
  const prefix = admin ? 'cats' : 'dogs'
  await query(select(prefix))
}
