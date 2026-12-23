import { read } from 'db'
type Color = 'c1' | 'c2' | 'c3' | 'c4' | 'c5'
function selectSql(left: Color, right: Color) {
  return `SELECT id FROM cats_${left} JOIN dogs_${right} USING (id)`
}
export function list(color: Color) {
  return read(selectSql(color, color))
}
