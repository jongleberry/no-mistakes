import { read } from '@app/db'

export async function byName(name: string) {
  const values: unknown[] = []
  return await read(`SELECT id FROM widgets WHERE name = $${values.push(name)}`, values)
}

export async function byNameAndOwner(name: string, ownerId: string) {
  const values = []
  return await read(
    `SELECT id FROM widgets WHERE name = $${values.push(name)} AND owner_id = $${values.push(ownerId)}::uuid`,
    values,
  )
}

export async function afterFixedParameter(id: string, name: string) {
  const values = [id]
  return await read(`SELECT id FROM widgets WHERE id >= $1 AND id <= $${values.push(name)}`, values)
}

export async function byCount(name: string) {
  const values: string[] = []
  values.push(name)
  return await read(`SELECT id FROM widgets WHERE name = $${values.length}`, values)
}

export async function byNamedPosition(name: string) {
  const values: unknown[] = []
  const position = values.push(name)
  const next = position + 1
  values.push(name)
  return await read(`SELECT id FROM widgets WHERE name = $${position} OR label = $${next}`, values)
}

export async function withCallerValues(values: readonly unknown[], limit: number) {
  return await read(
    `SELECT id FROM widgets WHERE name = $${values.length - 1} LIMIT $${values.length + 1}`,
    [...values, limit],
  )
}

export async function withGenericArray(values: Array<string>, name: string) {
  return await read(`SELECT id FROM widgets WHERE name = ANY($${values.push(name)}::text[])`, values)
}

export async function optionalLimit(limit?: number) {
  const values: number[] = []
  return await read(`SELECT id FROM widgets LIMIT ${limit ? `$${values.push(limit)}` : 'ALL'}`, values)
}

export async function namedStatement(name: string) {
  const values: unknown[] = []
  const text = `SELECT id FROM widgets WHERE name = $${values.push(name)}`
  return await read(text, values)
}
