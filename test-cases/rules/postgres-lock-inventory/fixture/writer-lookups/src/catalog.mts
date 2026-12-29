import { defaults } from 'catalog-client'
import { read } from '@demo/database'
import sql from 'sql-template-strings'

export function load(ref) {
  const api = client()
  return api.items.fetch(ref, { settings: defaults })
}

export async function previous(ref) {
  const { rows } = await read(sql`SELECT code FROM archive WHERE ref = ${ref}`)
  return rows[0]?.code ?? null
}

export function decorate(entry) { return { zone: entry.area } }
export async function options(entry) { return [{ hint: entry.area }] }
export async function suffix() { return sql`FOR UPDATE` }
export async function wrapped() { return { text: sql`FOR UPDATE` } }

export async function changed(ref) {
  const { rows } = await read(sql`SELECT code FROM archive WHERE ref = ${ref}`)
  rows[0].code = sql`FOR UPDATE`
  return rows[0].code
}

const fallback = { label: 'default' }

export function section(item) {
  return { zone: item.zone ?? fallback.label }
}

export async function ranked(input) {
  return (await fetchItems(input)).filter(row => row.visible)
}

export function directClient(id) {
  return client().items.fetch(id)
}

export async function clauses() {
  return (await collect([sql`FOR UPDATE`])).filter(Boolean)
}
