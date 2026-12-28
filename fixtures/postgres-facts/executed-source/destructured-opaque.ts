import { read } from 'db'
import sql from 'sql-template-strings'

export async function tagged(id) {
  const q = sql`SELECT 5 FOR SHARE`
  const { rows } = await read(sql`SELECT id FROM t WHERE id = ${id}`)
  return read(q)
}
export async function parameterArray(id) {
  const q = sql`SELECT 5 FOR SHARE`
  const { rows } = await read('SELECT id FROM t WHERE id = $1', [id])
  return read(q)
}
export async function session() {
  const q = sql`SELECT 5 FOR SHARE`
  const { user } = await getSession()
  return read(q)
}
export async function literal() {
  const q = sql`SELECT 5 FOR SHARE`
  const { rows } = await read('SELECT 1')
  return read(q)
}
export async function noPattern(id) {
  const q = sql`SELECT 5 FOR SHARE`
  await read(sql`SELECT id FROM t WHERE id = ${id}`)
  return read(q)
}
export async function sameBuilder() {
  const q = sql`SELECT 5 FOR SHARE`
  const { rows } = await read(q)
  return read(q)
}
export async function explicitMember() {
  const q = sql`SELECT 5 FOR SHARE`
  const result = await read('SELECT 1')
  const rows = result.rows
  return read(q)
}
export async function nested() {
  const q = sql`SELECT 5 FOR SHARE`
  const { session: { user: name } } = await getSession()
  return read(q)
}
export async function renamed() {
  const q = sql`SELECT 5 FOR SHARE`
  const { user: name } = await getSession()
  return read(q)
}
export async function defaulted(fallback) {
  const q = sql`SELECT 5 FOR SHARE`
  const { user = fallback } = await getSession()
  return read(q)
}
export async function rest() {
  const q = sql`SELECT 5 FOR SHARE`
  const { user, ...other } = await getSession()
  return read(q)
}
export async function untagged() {
  const { user } = await getSession()
  return read(`SELECT id FROM t WHERE name = ${user}`)
}
export async function passedToUnknown() {
  const q = sql`SELECT 5 FOR SHARE`
  const { user } = await getSession(q)
  return read(q)
}
