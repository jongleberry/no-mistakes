import { read } from 'db'
type Page = 'p1' | 'p2' | 'p3' | 'p4' | 'p5' | 'p6' | 'p7' | 'p8' | 'p9'
function selectSql(page: Page, all: boolean) {
  return all ? `SELECT id FROM cats_${page}` : `SELECT id FROM dogs_${page}`
}
export function list(page: Page, all: boolean) {
  return read(selectSql(page, all))
}
