import { read } from '@example/db'

const TABLES = ['alpha_rows', 'skipped_rows'] as const
const kept = TABLES.filter((table, index, all) => {
  ;(all as unknown as string[]).push('delta_rows')
  return table !== 'skipped_rows'
})

export function load() {
  for (const table of TABLES) {
    read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
  }
}
