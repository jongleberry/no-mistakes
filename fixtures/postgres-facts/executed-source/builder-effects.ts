import { read } from 'db'
import sql from 'sql-template-strings'

function closure() {
  const mutate = () => query.append(sql` FOR UPDATE`)
  const query = sql`SELECT 1`
  return { query, other: mutate() }
}
function tagged() {
  const query = sql`SELECT 2`
  return { query, meta: { other: tag`${query.append(sql` FOR UPDATE`)}` } }
}
function withDefault() {
  const query = sql`SELECT 3`
  return { query, other: undefined }
}
function select() {
  return sql`SELECT 4`
}
function shadowed() {
  const select = () => sql`SELECT 4 FOR UPDATE`
  const query = select()
  return { query }
}

export function closureRead() {
  const { query } = closure()
  return read(query)
}
export function taggedRead() {
  const { query } = tagged()
  return read(query)
}
export function defaultRead() {
  const { query, other = query.append(sql` FOR UPDATE`) } = withDefault()
  return read(query)
}
export function shadowRead() {
  const { query } = shadowed()
  return read(query)
}
export async function unrelated() {
  const query = sql`SELECT 5 FOR SHARE`
  const { rows } = await read('SELECT 6')
  return read(query)
}
