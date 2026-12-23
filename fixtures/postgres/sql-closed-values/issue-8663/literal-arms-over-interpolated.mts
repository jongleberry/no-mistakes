import { read } from 'db'
import { oneOf } from 'guards'
declare function log(a: string, b: string): void
function selectSql(color: string, size: string) {
  log(color, size)
  return `SELECT id FROM cats_${color}`
}
export function list(input: string) {
  const color = oneOf(input, ['c1', 'c2', 'c3', 'c4', 'c5'])
  const size = oneOf(input, ['z1', 'z2', 'z3', 'z4', 'z5'])
  return read(selectSql(color, size))
}
