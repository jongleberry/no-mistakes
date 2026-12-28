import { read } from 'db'
import sql from 'sql-template-strings'

function inline() {
  return { query: sql`/* inline */ SELECT 1` }
}
function shared() {
  const query = sql`SELECT 2`
  return { query, alias: query }
}
function duplicate() {
  const query = sql`SELECT 3`
  const other = sql`SELECT 4`
  return { query, query: other }
}
function dynamic(input) {
  const query = sql`SELECT 5`
  return { query, other: input() }
}
export function known() {
  const { query } = inline()
  return read(query)
}
export function alias() {
  const { query, alias } = shared()
  alias.append(sql` FOR UPDATE`)
  return read(query)
}
export function repeated() {
  const { query } = duplicate()
  return read(query)
}
export function effects(input) {
  const { query } = dynamic(input)
  return read(query)
}
export function shadow(inline) {
  const { query } = inline()
  return read(query)
}
export function computed(key) {
  const { [key]: query } = inline()
  return read(query)
}
export function rest() {
  const { ...rest } = inline()
  return read(rest.query)
}
export function missing() {
  const { missing } = inline()
  return read(missing)
}
export function twice() {
  const { query, query: alias } = inline()
  alias.append(sql` FOR UPDATE`)
  return read(query)
}
