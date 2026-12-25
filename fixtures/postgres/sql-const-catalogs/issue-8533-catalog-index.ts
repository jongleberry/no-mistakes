import { read } from '@data-stores/psql'

const catalog = {
  cat: { table: 'cats', column: 'cat_id' },
  dog: { table: 'dogs', column: 'dog_id' },
} as const

export async function lookup3(input: { kind: keyof typeof catalog }) {
  const target = catalog[input.kind]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 1: mutated catalog
const mutatedCatalog = {
  cat: { table: 'cats', column: 'cat_id' },
  dog: { table: 'dogs', column: 'dog_id' },
}
mutatedCatalog.cat.table = 'evil'

export async function lookupMutatedCatalog(input: { kind: keyof typeof mutatedCatalog }) {
  const target = mutatedCatalog[input.kind]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 2: exported catalog
export const exportedCatalog = {
  cat: { table: 'cats', column: 'cat_id' },
} as const

export async function lookupExportedCatalog(input: { kind: keyof typeof exportedCatalog }) {
  const target = exportedCatalog[input.kind]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 3: input property mutated before lookup
const inputCatalog = {
  cat: { table: 'cats', column: 'cat_id' },
  dog: { table: 'dogs', column: 'dog_id' },
} as const

export async function lookupMutatedInput(input: { kind: keyof typeof inputCatalog }) {
  input.kind = 'dog'
  const target = inputCatalog[input.kind]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 4: optional property (could be undefined)
const optCatalog = {
  cat: { table: 'cats', column: 'cat_id' },
  dog: { table: 'dogs', column: 'dog_id' },
} as const

export async function lookupOptionalInput(input: { kind?: keyof typeof optCatalog }) {
  const target = optCatalog[input.kind!]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 5: open string key
const openCatalog = {
  cat: { table: 'cats', column: 'cat_id' },
  dog: { table: 'dogs', column: 'dog_id' },
} as const

export async function lookupOpenKey(input: { kind: string }) {
  const target = openCatalog[input.kind as keyof typeof openCatalog]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}
