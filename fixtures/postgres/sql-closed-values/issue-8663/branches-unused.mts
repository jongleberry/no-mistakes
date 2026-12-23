import { read } from 'db'
type Page = 'p1' | 'p2' | 'p3' | 'p4' | 'p5' | 'p6' | 'p7' | 'p8' | 'p9'
declare function log(value: string): void
function selectSql(page: Page, all: boolean) {
  log(page)
  return all ? 'SELECT id FROM cats' : 'SELECT id FROM dogs'
}
export function list(page: Page, all: boolean) {
  return read(selectSql(page, all))
}
