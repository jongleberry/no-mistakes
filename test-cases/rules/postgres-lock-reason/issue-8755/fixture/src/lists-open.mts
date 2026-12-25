import { read } from '@app/db'
import { sharedFilters } from './shared.mts'

export async function pushedInLoop(names: string[]) {
  const filters = ['deleted_at IS NULL']
  for (const name of names) filters.push(`name <> $${names.indexOf(name)}`)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, names)
}

export async function pushedInCallback(names: string[]) {
  const filters = ['deleted_at IS NULL']
  names.forEach(() => filters.push('name IS NOT NULL'))
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

function addFilters(filters: string[]) {
  filters.push('FALSE')
}

export async function passedOn() {
  const filters = ['deleted_at IS NULL']
  addFilters(filters)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function aliased() {
  const filters = ['deleted_at IS NULL']
  const more = filters
  more.push('FALSE')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function joinedInCallback(run: (work: () => unknown) => unknown) {
  const filters = ['deleted_at IS NULL']
  run(() => read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`))
  filters.push('FALSE')
}

export async function spreadIntoList(extra: string[]) {
  const filters = ['deleted_at IS NULL', ...extra]
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function spreadIntoPush(extra: string[]) {
  const filters = ['deleted_at IS NULL']
  filters.push(...extra)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function unknownItem(condition: string) {
  const filters = ['deleted_at IS NULL']
  filters.push(condition)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function unknownPart(column: string) {
  const filters = [`${column} IS NULL`]
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function emptyItem(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  filters.push(mine ? 'owner_id = $1' : '')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' ')}`, [mine])
}

export async function replacedItem() {
  const filters = ['deleted_at IS NULL']
  filters[0] = 'TRUE'
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function otherMethod() {
  const filters = ['deleted_at IS NULL', 'FALSE']
  filters.pop()
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function reassigned(mine: boolean) {
  let filters = ['deleted_at IS NULL']
  if (mine) filters = ['owner_id = $1']
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [mine])
}

export async function pushedInsideStatement() {
  const filters = ['deleted_at IS NULL']
  return await read(
    `SELECT ${filters.push('FALSE')} FROM widgets WHERE ${filters.join(' AND ')}`,
  )
}

export async function twoSeparators(any: boolean) {
  const filters = ['deleted_at IS NULL', 'archived_at IS NULL']
  if (any) return await read(`SELECT id FROM widgets WHERE ${filters.join(' OR ')}`)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function unknownSeparator(separator: string) {
  const filters = ['deleted_at IS NULL', 'archived_at IS NULL']
  return await read(`SELECT id FROM widgets WHERE ${filters.join(separator)}`)
}

export async function defaultSeparator() {
  const columns = ['id', 'name']
  return await read(`SELECT ${columns.join()} FROM widgets`)
}

export async function importedList() {
  return await read(`SELECT id FROM widgets WHERE ${sharedFilters.join(' AND ')}`)
}

export async function changedInTry(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  try {
    if (mine) filters.push('owner_id = $1')
    await read('SELECT 1')
  } catch {
    filters.push('FALSE')
  }
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [mine])
}

export async function lengthWritten(short: boolean) {
  const filters = ['deleted_at IS NULL', 'FALSE']
  if (short) filters.length = 1
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}
