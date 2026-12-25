import { read } from '@app/db'
import sql from 'sql-template-strings'

const TEXT = 'id, label, created_at'
const NAMES = ['id', 'label', 'created_at'] as const
const KEYS = Object.keys({ id: true, label: true, created_at: true })
const EXPRESSIONS = { id: 'w.id', label: 'upper(w.label) AS label' }
const FROM_KEYS = KEYS.join(', ')
const FROM_VALUES = Object.values(EXPRESSIONS).join(', ')

function fixed(): string {
  return NAMES.join(', ')
}

function aliased(alias: string): string {
  return NAMES.map(name => `${alias}.${name}`).join(', ')
}

function optionalAlias(alias?: string): string {
  const prefix = alias ? `${alias}.` : ''
  return NAMES.map(name => `${prefix}${name}`).join(', ')
}

const joinColumns = (names: readonly string[], alias: string) =>
  names.map(name => `${alias}.${name}`).join(', ')

function nested(alias: string): string {
  return joinColumns(NAMES, alias)
}

export async function appendsText(id: string) {
  return await read(sql`SELECT `.append(TEXT).append(sql` FROM widgets w WHERE w.id = ${id}`))
}

export async function fromKeys() {
  return await read(`SELECT ${FROM_KEYS} FROM widgets w`)
}

export async function fromValues() {
  return await read(`SELECT ${FROM_VALUES} FROM widgets w`)
}

export async function fromValuesInPlace() {
  return await read(`SELECT ${Object.values(EXPRESSIONS).join(', ')} FROM widgets w`)
}

export async function callsFixed(id: string) {
  return await read(sql`SELECT `.append(fixed()).append(sql` FROM widgets w WHERE w.id = ${id}`))
}

export async function callsAliased(id: string) {
  return await read(
    sql`SELECT `.append(aliased('w')).append(sql` FROM widgets w WHERE w.id = ${id}`),
  )
}

export async function callsWithoutAlias() {
  return await read(`SELECT ${optionalAlias()} FROM widgets w`)
}

export async function callsWithAlias() {
  return await read(`SELECT ${optionalAlias('w')} FROM widgets w`)
}

export async function callsNested() {
  return await read(`SELECT ${nested('w')} FROM widgets w`)
}
