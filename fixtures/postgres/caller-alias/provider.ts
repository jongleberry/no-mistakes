import { query } from '@example/db'

export const tables = [{ table: 'a_votes' }, { table: 'a_votes' }] as const
export const types = [{ table: 'a_votes' }] as const

export function projected(t: (typeof tables)[number]['table']) {
  query(`SELECT 1 FROM ${t} ${t === 'a_votes' ? 'LIMIT 1' : ''}`)
}

export function explicit(t: 'a_votes' | 'b_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export function untouched(t: (typeof types)[number]['table']) {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export function before(t: 'a_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export function other(t: 'a_votes') {
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export function independent({ table }: { table: string }, t: 'a_votes') {
  const text = table.trim()
  console.log(text)
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export function guarded(t: 'a_votes' | 'b_votes') {
  if (t !== 'a_votes' && t !== 'b_votes') throw new Error('unknown table')
  query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export async function waited(t: 'a_votes') {
  await query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export function returned(t: 'a_votes') {
  return query(`SELECT 1 FROM ${t} LIMIT 1`)
}

export async function safe(t: 'a_votes') {
  return await query(`SELECT 1 FROM ${t} LIMIT 1`)
}
