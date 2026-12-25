import { read } from 'db'
declare function log(a: string, b: string): void
function selectSql(color: string, size: string) {
  log(color, size)
  return 'SELECT id FROM cats'
}
export function list(n: number) {
  const color = n === 1 ? 'c1' : n === 2 ? 'c2' : n === 3 ? 'c3' : n === 4 ? 'c4' : 'c5'
  const size = n === 1 ? 'z1' : n === 2 ? 'z2' : n === 3 ? 'z3' : n === 4 ? 'z4' : 'z5'
  return read(selectSql(color, size))
}
