import { write } from '@example/db'

export const TARGETS = [
  { table: 'alpha_rows', column: 'alpha_id' },
  { table: 'beta_rows', column: 'beta_id' },
  { table: 'gamma_rows', column: 'gamma_id' },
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
       SELECT 1 FROM links m WHERE m.${target.column} = entity.id)`,
    [ids],
  )
}

export const [HEAD] = ['alpha_rows'] as const
