import { sql } from '@example/db'

export function assertName(name: string) {
  if (!/^[a-z]+$/.test(name)) throw new Error('invalid name')
}

export function byName(name: string) {
  assertName(name)
  return sql`SELECT id FROM items WHERE name = ${name} OFFSET 1`
}

export function checkRow(row: { since?: Date | string }) {
  const message = 'unexpected date'
  if (row.since instanceof Date) throw new Error(message)
}

export function byRow(name: string) {
  checkRow({ since: name })
  return sql`SELECT id FROM items WHERE name = ${name} OFFSET 1`
}

export function checkInputs(row: { since?: string | Date }, name: string, value: unknown) {
  if (value instanceof Date) throw new Error('unexpected date')
  if ('since' in row && typeof row?.since === 'string' && row.since !== name) {
    throw new Error(`unexpected ${name}`)
  }
  const label = `item ${name}`
  if (name.trim().length < 1 || label === '') throw new Error('missing name')
  if (row?.since instanceof Date) throw new Error('unexpected date')
}

export function byInputs(name: string) {
  checkInputs({ since: name }, name, name)
  return sql`SELECT id FROM items WHERE name = ${name} OFFSET 1`
}

export function changesBuilder(builder: { append(text: string): unknown }) {
  if (builder.append(' LIMIT 1') instanceof Date) throw new Error()
  return 'done'
}

export function validateBeforeUse(builder: unknown, name: string) {
  if (!/^[a-z]+$/.test(name)) throw new Error('invalid name')
  if (builder instanceof Date) throw new Error('unexpected date')
}

export function byBuilder(name: string) {
  const statement = sql`SELECT id FROM items WHERE name = ${name} OFFSET 1`
  validateBeforeUse(statement, name)
  return statement
}
