import { read } from 'db'
type Color = 'c1' | 'c2' | 'c3' | 'c4' | 'c5'
type Size = 'z1' | 'z2' | 'z3' | 'z4' | 'z5'
declare function log(a: string, b: string): void
function selectSql(color: Color, size: Size) {
  log(color, size)
  return 'SELECT id FROM cats'
}
export function list(color: Color, size: Size) {
  return read(selectSql(color, size))
}
