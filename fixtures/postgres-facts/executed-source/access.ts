import { read, write } from '@fixture/db'
import { sql } from '@fixture/sql'
import { columns, cte } from './columns'

export async function listItems() {
  const query = sql`/* listItems */ SELECT `
  query.append(columns())
  query.append(sql` FROM items`)
  return read(query)
}
export async function listNames() {
  return read(sql`/* listNames */ SELECT name FROM items`)
}
export async function listChanged() {
  return read(sql`/* listChanged */ WITH ${cte()} SELECT id FROM changed`)
}
export async function listRecent() {
  return read(sql`/* listRecent */ WITH changed AS (SELECT id FROM items) SELECT id FROM changed`)
}
export async function touchItems() {
  const query = sql`/* touchItems */ UPDATE items SET `
  query.append(columns())
  return write(query)
}
export async function touchNames() {
  return write(sql`/* touchNames */ UPDATE items SET name = ${'x'}`)
}
export async function either(all: boolean) {
  return write(all ? 'DELETE FROM items' : 'SELECT id FROM items')
}
export async function unknownText(text: string) {
  return read(text)
}
