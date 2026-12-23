import { read } from 'db'
type Page = 'p1' | 'p2' | 'p3' | 'p4' | 'p5' | 'p6' | 'p7' | 'p8' | 'p9' | 'p10'
type Table = 'cats' | 'dogs'
declare function log(value: string): void
function selectSql(page: Page, table: Table) {
  log(table)
  return `SELECT id FROM cats_${page}`
}
export function list(page: Page, table: Table) {
  return read(selectSql(page, table))
}
