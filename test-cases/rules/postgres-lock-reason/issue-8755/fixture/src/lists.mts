import { read } from '@app/db'

const DELETED = 'deleted_at IS NULL'

export async function optionalFilter(id: string, includeDeleted: boolean) {
  const filters = ['id = $1']
  if (!includeDeleted) filters.push('deleted_at IS NULL')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [id])
}

export async function fixedList() {
  const columns = ['id', 'name'] as const
  return await read(`SELECT ${columns.join(', ')} FROM widgets`)
}

export async function numberedFilter(name?: string) {
  const filters: string[] = ['claimed_at IS NULL']
  const values: unknown[] = []
  if (name) filters.push(`name = $${values.push(name)}`)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, values)
}

export async function eitherFilter(name: string, exact: boolean) {
  const filters: string[] = []
  const values: unknown[] = []
  if (exact) {
    filters.push(`name = $${values.push(name)}`)
  } else {
    filters.push(`name ILIKE $${values.push(name)}`, 'archived_at IS NULL')
  }
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, values)
}

export async function shortCircuit(includeDeleted: boolean, mine: boolean, ownerId: string) {
  const filters = ['TRUE']
  includeDeleted || filters.push(DELETED)
  mine ? filters.push('owner_id = $1') : filters.push('owner_id <> $1')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [ownerId])
}

export async function switched(kind: 'open' | 'closed' | 'all') {
  const filters = ['deleted_at IS NULL']
  switch (kind) {
    case 'open':
      filters.push('closed_at IS NULL')
      break
    case 'closed':
      filters.push('closed_at IS NOT NULL')
      break
    default:
      break
  }
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}

export async function joinedTwice(name?: string) {
  const filters = ['deleted_at IS NULL']
  if (name) filters.push('name = $1')
  const total = await read(`SELECT count(*) FROM widgets WHERE ${filters.join(' AND ')}`, [name])
  filters.push('id > $2')
  const page = await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name, 0])
  return { total, page }
}

export async function concatenated(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  return await read('SELECT id FROM widgets WHERE ' + filters.join(' AND '), [mine])
}

export async function heldInConstant(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  const where = filters.join(' AND ')
  return await read(`SELECT id FROM widgets WHERE ${where}`, [mine])
}

export async function constantBeforePush(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  const where = filters.join(' AND ')
  filters.push('FALSE FOR UPDATE')
  return await read(`SELECT id FROM widgets WHERE ${where}`, [mine])
}

export async function thrownFirst(name?: string) {
  const filters = ['deleted_at IS NULL']
  if (!name) throw new Error('name is required')
  filters.push('name = $1')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name])
}

export async function sameNameInside(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  if (mine) {
    const filters = ['owner_id = $1']
    filters.push('shared')
    await read(`SELECT id FROM widgets WHERE ${filters.join(' OR ')}`, [mine])
  }
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`)
}
