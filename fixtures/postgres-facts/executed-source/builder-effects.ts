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

function stringBind() {
  const state = 'ready'
  return { query: sql`SELECT id FROM items WHERE state = ${state} FOR UPDATE` }
}
export function stringRead() {
  const { query } = stringBind()
  return read(query)
}
export async function exposedToRows() {
  const query = sql`SELECT 7`
  const { rows } = await read(query)
  return read(query)
}

function reassigned() {
  let query = 'SELECT 8'
  const applyLock = () => { query += ' FOR UPDATE' }
  const metadata = applyLock()
  return { query, metadata }
}
function reassignedAlias() {
  const original = 'SELECT 9'
  let query = original
  const applyLock = () => { query = original + ' FOR UPDATE' }
  return { metadata: applyLock(), query }
}
export function changedStrings() {
  const { query: first } = reassigned()
  const { query: second } = reassignedAlias()
  read(first)
  return read(second)
}
