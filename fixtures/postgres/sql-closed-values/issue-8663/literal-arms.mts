import { read } from 'db'
import { oneOf } from 'guards'
type Page = 'p1' | 'p2' | 'p3' | 'p4' | 'p5' | 'p6' | 'p7' | 'p8' | 'p9'
declare function log(value: string): void
function selectSql(table: string, page: Page) {
  log(page)
  return `SELECT id FROM ${table}`
}
export function list(input: string, page: Page) {
  const table = oneOf(input, ['cats', 'dogs'])
  return read(selectSql(table, page))
}
