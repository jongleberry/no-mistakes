import { read } from '@example/db'
import { TARGETS } from '../shared/targets.mjs'

export function findTarget(tableName: string) {
  const target = TARGETS.find(entry => entry.table === tableName)
  if (!target) return
  return read(`SELECT ${target.column} FROM ${target.table} ORDER BY id DESC LIMIT 1`)
}
