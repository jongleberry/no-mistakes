import { write } from '@example/db'

export const TABLES = ['alpha_rows', 'beta_rows'] as const

export function updateRows(id: string) {
  for (const table of TABLES) {
    write(`UPDATE ${table} AS entity SET updated_at = NOW()
      WHERE entity.id = $1`, [id])
  }
}
