import { read } from '@app/db'

export async function canBeEmpty(ids: string[], names: string[]) {
  const filters: string[] = []
  const values: unknown[] = []
  if (ids.length > 0) filters.push(`id = ANY($${values.push(ids)}::uuid[])`)
  if (names.length > 0) filters.push(`name = ANY($${values.push(names)}::text[])`)
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' OR ')}`, values)
}

export async function manyFilters(search: Record<string, string | undefined>) {
  const filters = ['deleted_at IS NULL']
  if (search.name) filters.push('name = $1')
  if (search.label) filters.push('label = $2')
  if (search.owner) filters.push('owner_id = $3')
  if (search.color) filters.push('color = $4')
  if (search.shape) filters.push('shape = $5')
  return await read(`SELECT id FROM widgets WHERE ${filters.join(' AND ')}`, [search])
}
