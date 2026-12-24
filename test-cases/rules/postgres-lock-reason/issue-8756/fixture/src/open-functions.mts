import { read } from '@app/db'
import { imported } from './formatters.mts'

// Each form has its own list, so one that may change its list hides no other.
let suffix = '_a'
const OUTER = ['id', 'label']
const outer = (name: string) => `${name}${suffix}`

export async function readsOuterVariable() {
  suffix = '_b'
  return await read(`SELECT ${OUTER.map(name => outer(name)).join(', ')} FROM widgets w`)
}

const CHANGED = ['id', 'label']
function change(name: string): string {
  CHANGED.push('created_at')
  return name
}

export async function changesTheList() {
  return await read(`SELECT ${CHANGED.map(name => change(name)).join(', ')} FROM widgets w`)
}

export async function listThatWasChanged() {
  return await read(`SELECT ${CHANGED.join(', ')} FROM widgets w`)
}

const RECURSIVE = ['id', 'label']
const recursive = (name: string): string => (name === 'id' ? name : recursive('id'))

export async function callsItself() {
  return await read(`SELECT ${RECURSIVE.map(name => recursive(name)).join(', ')} FROM widgets w`)
}

const ASYNC = ['id', 'label']
const later = async (name: string) => name

export async function isAsync() {
  return await read(`SELECT ${ASYNC.map(name => later(name)).join(', ')} FROM widgets w`)
}

const IMPORTED = ['id', 'label']

export async function comesFromAnotherModule() {
  return await read(`SELECT ${IMPORTED.map(name => imported(name)).join(', ')} FROM widgets w`)
}

const METHOD = ['id', 'label']
const upper = (name: string) => name.toUpperCase()

export async function callsAMethod() {
  return await read(`SELECT ${METHOD.map(name => upper(name)).join(', ')} FROM widgets w`)
}

const DEFAULTED = ['id', 'label']
const defaulted = (name: string, alias = 'w') => `${alias}.${name}`

export async function hasADefault() {
  return await read(`SELECT ${DEFAULTED.map(name => defaulted(name)).join(', ')} FROM widgets w`)
}

const REPLACED = ['id', 'label']
function replaced(name: string): string {
  return name
}
// @ts-expect-error A script may still assign to a function name.
replaced = (name: string) => `other.${name}`

export async function isAssignedTo() {
  return await read(`SELECT ${REPLACED.map(name => replaced(name)).join(', ')} FROM widgets w`)
}

const SHADOWED = ['id', 'label']
const shadow = (name: string) => `w.${name}`

export async function isShadowed(shadow: (name: string) => string) {
  return await read(`SELECT ${SHADOWED.map(name => shadow(name)).join(', ')} FROM widgets w`)
}

const STATEMENTS = ['id', 'label']
function statements(name: string): string {
  const text = `w.${name}`
  return text
}

export async function hasTwoStatements() {
  return await read(`SELECT ${STATEMENTS.map(name => statements(name)).join(', ')} FROM widgets w`)
}

const FROM_CALLER = ['id', 'label']
const aliased = (alias: string, name: string) => `${alias}.${name}`

export async function argumentFromCaller(alias: string) {
  return await read(`SELECT ${FROM_CALLER.map(name => aliased(alias, name)).join(', ')} FROM widgets w`)
}

export const EXPORTED = ['id', 'label']

export async function exportedList() {
  return await read(`SELECT ${EXPORTED.map(name => shadow(name)).join(', ')} FROM widgets w`)
}
