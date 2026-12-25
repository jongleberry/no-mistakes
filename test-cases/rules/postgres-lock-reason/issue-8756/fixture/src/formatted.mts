import { read } from '@app/db'
import sql from 'sql-template-strings'
import {
  CHOSEN,
  FORMATTED,
  FROM_KEYS,
  FROM_VALUES,
  insideFunction,
  NESTED,
  PLAIN,
  QUOTED,
} from './formatted-columns.mts'
import { FROM_OBJECT } from './object-columns.mts'

const NAMES = ['id', 'label'] as const
const LOCKED = ['FROM widgets w', 'FOR UPDATE'] as const

function format(name: string): string {
  return `w.${name}`
}

const clause = (text: string) => `${text}`

export async function importedText() {
  return await read(`SELECT ${FORMATTED} FROM widgets w`)
}

export async function importedAppend(id: string) {
  return await read(sql`SELECT `.append(FORMATTED).append(sql` FROM widgets w WHERE w.id = ${id}`))
}

export async function importedQuoted() {
  return await read(`SELECT ${QUOTED} FROM widgets w`)
}

export async function importedChosen() {
  return await read(`SELECT ${CHOSEN} FROM widgets w`)
}

export async function importedNested() {
  return await read(`SELECT ${NESTED} FROM widgets w`)
}

export async function importedKeys() {
  return await read(`SELECT ${FROM_KEYS} FROM widgets w`)
}

export async function importedValues() {
  return await read(`SELECT ${FROM_VALUES} FROM widgets w`)
}

export async function importedPlain() {
  return await read(`SELECT ${PLAIN} FROM widgets w`)
}

export async function importedFunction() {
  return await read(`SELECT ${insideFunction()} FROM widgets w`)
}

export async function importedObject() {
  return await read(`SELECT ${FROM_OBJECT} FROM widgets w`)
}

export async function sameFile() {
  return await read(`SELECT ${NAMES.map(name => format(name)).join(', ')} FROM widgets w`)
}

export async function lockFromCallback() {
  return await read(`SELECT w.id ${LOCKED.map(text => clause(text)).join(' ')}`)
}
