import { beginTransaction } from '@example/db'
export const columns = [{ key: 'docked_at' }, { key: 'sailed_at' }] as const
export async function update(clock: string) {
  const query = await beginTransaction()
  const column = columns.find(name => name.key === clock)
  if (!column) throw new Error(clock)
  await query(`UPDATE boats SET ${column.key} = COALESCE(${column.key}, CURRENT_TIMESTAMP) WHERE id = $1`, ['id'])
}
