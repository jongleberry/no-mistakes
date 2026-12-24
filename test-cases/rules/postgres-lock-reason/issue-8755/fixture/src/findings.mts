import { read } from '@app/db'

export async function claim(name: string | undefined) {
  const filters = ['claimed_at IS NULL']
  const values: unknown[] = []
  if (name) filters.push(`name = $${values.push(name)}`)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')} FOR UPDATE`, values)
}

export async function lockFromList(mine: boolean) {
  const clauses = ['deleted_at IS NULL']
  if (mine) clauses.push('ORDER BY id FOR UPDATE')
  return await read(`SELECT id FROM widgets WHERE ${clauses.join(' ')}`)
}

export async function lockWhenNotEmpty(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')} FOR UPDATE`, [name])
}

export async function page(offset: number) {
  const values: unknown[] = []
  return await read(`SELECT id FROM widgets ORDER BY id OFFSET $${values.push(offset)}`, values)
}

export async function lockInConstant(mine: boolean) {
  const clauses = ['deleted_at IS NULL']
  if (mine) clauses.push('ORDER BY id FOR UPDATE')
  const where = clauses.join(' ')
  return await read(`SELECT id FROM widgets WHERE ${where}`)
}

export async function lockAfterAddedClause(mine: boolean) {
  const filters: string[] = []
  if (mine) filters.push('owner_id = $1')
  const where = filters.length ? 'WHERE ' + filters.join(' AND ') : ''
  return await read(`SELECT id FROM widgets ${where} FOR UPDATE`, [mine])
}
