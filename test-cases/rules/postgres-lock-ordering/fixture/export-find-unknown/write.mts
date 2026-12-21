import { beginTransaction } from '@example/db'
export const columns = ['docked_at', 'sailed_at'] as const
export async function update(clock: string) {
  const query = await beginTransaction()
  const column = columns.find(name => name === clock)
  if (!column) throw new Error(clock)
  await query(`UPDATE boats SET ${column} = COALESCE(${column}, CURRENT_TIMESTAMP) WHERE id = $1`, ['id'])
}
