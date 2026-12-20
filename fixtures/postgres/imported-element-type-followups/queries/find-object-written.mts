import { read } from '@example/db'
import { WRITTEN_TARGETS } from '../shared/written-targets.mjs'

export function findWrittenTarget(tableName: string) {
  const target = WRITTEN_TARGETS.find(entry => entry.table === tableName)
  if (!target) return
  return read(`SELECT ${target.column} FROM ${target.table} ORDER BY id DESC LIMIT 1`)
}
