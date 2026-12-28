import { read } from 'db'
import sql from 'sql-template-strings'
import { imported } from './helper'

function literal() {
  const text = sql`SELECT id FROM items FOR SHARE`
  return { text, limit: 10 }
}
function local() {
  const limit = 10
  const text = sql`SELECT id FROM posts FOR SHARE`
  return { text, limit }
}
function parameter(id) {
  const text = sql`SELECT id FROM users FOR SHARE`
  return { text, id }
}
function siblingCall(id) {
  const text = sql`SELECT id FROM tags FOR SHARE`
  return { text, values: makeValues(id) }
}

export async function load(id) {
  const { text: a } = literal()
  await read(a)
  const { text: b } = local()
  await read(b)
  const { text: c, id: unknown } = parameter(id)
  await read(c)
  await read(unknown)
  const { text: d, values } = siblingCall(id)
  await read(d)
  await read(values)
  const { text: e } = imported(id)
  await read(e)
}

export async function mutations(id) {
  const escaped = literal()
  change(escaped)
  await read(escaped.text)
  const written = literal()
  written.text = id
  await read(written.text)
}

function exposed() {
  const text = sql`SELECT id FROM hidden FOR SHARE`
  return { text, values: change(text) }
}

export function unsafeRead() {
  const { text } = exposed()
  return read(text)
}
