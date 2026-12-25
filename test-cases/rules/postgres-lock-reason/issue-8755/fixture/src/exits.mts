import { read } from '@app/db'

export async function returnedFirst(name?: string) {
  const filters = ['deleted_at IS NULL']
  if (!name) return []
  filters.push('name = $1')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name])
}

export async function nothingToFilter(ids: string[], names: string[]) {
  const filters: string[] = []
  const values: unknown[] = []
  if (ids.length > 0) filters.push(`id = ANY($${values.push(ids)}::uuid[])`)
  if (names.length > 0) filters.push(`name = ANY($${values.push(names)}::text[])`)
  if (filters.length === 0) return []
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' OR ')}`, values)
}

export async function nothingToSet(name?: string) {
  const sets: string[] = []
  if (name) sets.push('name = $1')
  if (!sets.length) throw new Error('nothing to change')
  return await read(`UPDATE widgets SET ${sets.join(', ')} WHERE id = $2`, [name])
}

export async function onlyWithFilters(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  if (filters.length > 0) {
    return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [name])
  }
  return await read('SELECT id FROM widgets')
}

export async function optionalClause(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  const where = filters.length ? `WHERE ${filters.join(' AND ')}` : ''
  return await read(`SELECT id FROM widgets ${where}`, [name])
}

export async function clauseConstants(cutoff: string | null, size: number, ids?: string[]) {
  const values: unknown[] = []
  const due = cutoff === null ? 'done_at IS NOT NULL' : `id < $${values.push(cutoff)}::uuid`
  const scope = ids === undefined ? '' : `AND id = ANY($${values.push(ids)}::uuid[])`
  const limit = `$${values.push(size)}`
  return await read(`SELECT id FROM widgets WHERE ${due} ${scope} LIMIT ${limit}`, values)
}

export async function clauseWithList(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  const where = `WHERE ${filters.join(' AND ')}`
  return await read(`SELECT id FROM widgets ${where}`, [mine])
}

export async function assignedText(name?: string) {
  let text = 'SELECT id FROM widgets'
  if (!name) {
    text += ' FOR UPDATE'
    return text
  }
  text += ' WHERE name = $1'
  return await read(text, [name])
}

export async function otherwiseReturned(name?: string) {
  let text = 'SELECT id FROM widgets'
  if (name) text += ' WHERE name = $1'
  else return []
  return await read(text, [name])
}
