import { write } from '@example/db'

export const TARGETS = [
  { table: 'alpha_rows', membership: 'alpha_id' },
  { table: 'beta_rows', membership: 'beta_id' },
  { table: 'gamma_rows', membership: 'gamma_id' },
] as const

export function widen() {
  Object.assign(TARGETS[0], { table: 'delta_rows' })
}

type TableName = 'alpha_rows' | 'beta_rows' | 'gamma_rows'

export async function touch(tableName: TableName, ids: readonly string[]) {
  const target = TARGETS.find(entry => entry.table === tableName)
  if (!target) throw new Error(tableName)
  await write(
    `UPDATE ${target.table} AS entity SET updated_at = NOW()
     WHERE entity.id = ANY($1::uuid[]) AND NOT EXISTS (
       SELECT 1 FROM memberships m WHERE m.${target.membership} = entity.id)`,
    [ids],
  )
}
