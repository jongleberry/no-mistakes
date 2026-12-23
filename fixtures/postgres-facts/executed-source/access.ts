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
export async function listOwned(ownerId: string) {
  return read(sql`/* listOwned */ WITH recent AS (SELECT id FROM items WHERE owner_id = ${ownerId}) SELECT id FROM recent`)
}
export async function listShared(ownerId: string, teamId: string) {
  return read(sql`/* listShared */ WITH owned AS (SELECT id FROM items WHERE owner_id = ${ownerId}), shared AS (SELECT id FROM items WHERE team_id = ${teamId}) SELECT id FROM owned UNION SELECT id FROM shared`)
}
export async function listOwnedSorted(ownerId: string) {
  const query = sql`/* listOwnedSorted */ WITH recent AS (SELECT id FROM items WHERE owner_id = ${ownerId}) SELECT id FROM recent ORDER BY `
  query.append(columns())
  return read(query)
}
