import { read } from '@app/db'

// The clause is added with `+` instead of a template.
export async function optionalClause(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  const where = filters.length ? 'WHERE ' + filters.join(' AND ') : ''
  return await read(`SELECT id FROM widgets ${where}`, [name])
}

export async function clauseInTemplate(name?: string) {
  const filters: string[] = []
  if (name) filters.push('name = $1')
  return await read(
    `SELECT id FROM widgets ${filters.length ? 'WHERE ' + filters.join(' AND ') : ''}`,
    [name],
  )
}

export async function clauseInConstant(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  const where = 'WHERE ' + filters.join(' AND ')
  return await read(`SELECT id FROM widgets ${where}`, [mine])
}

export async function clauseBetweenTexts(mine: boolean) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  const where = 'WHERE (' + filters.join(' OR ') + ') AND ' + (mine ? 'shared' : 'NOT shared')
  return await read(`SELECT id FROM widgets ${where}`, [mine])
}

export async function literalClause(mine: boolean) {
  const where = mine ? 'WHERE ' + 'owner_id = $1' : ''
  return await read(`SELECT id FROM widgets ${where}`, [mine])
}

// A number added to text is printed.
export async function numberInText(short: boolean) {
  return await read(`SELECT id FROM widgets ${short ? 'LIMIT ' + 10 : ''}`)
}
