import { read } from '@data-stores/psql'

const names = { cat: 'cats', dog: 'dogs' } as const
const targets = [
  { table: names.cat, column: 'cat_id' },
  { table: names.dog, column: 'dog_id' },
] as const

export async function lookup(table: string) {
  const target = targets.find(row => row.table === table)
  if (!target) throw new Error()
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 1: mutated names object
const mutatedNames = { cat: 'cats', dog: 'dogs' }
mutatedNames.cat = 'other'
const mutatedTargets = [
  { table: mutatedNames.cat, column: 'cat_id' },
  { table: mutatedNames.dog, column: 'dog_id' },
] as const

export async function lookupMutated(table: string) {
  const target = mutatedTargets.find(row => row.table === table)
  if (!target) throw new Error()
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 2: exported names object
export const exportedNames = { cat: 'cats', dog: 'dogs' } as const
const exportedTargets = [
  { table: exportedNames.cat, column: 'cat_id' },
  { table: exportedNames.dog, column: 'dog_id' },
] as const

export async function lookupExported(table: string) {
  const target = exportedTargets.find(row => row.table === table)
  if (!target) throw new Error()
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}

// Losing twin 3: names passed on to external helper
declare function leak(x: unknown): void
const leakedNames = { cat: 'cats', dog: 'dogs' } as const
leak(leakedNames)
const leakedTargets = [
  { table: leakedNames.cat, column: 'cat_id' },
  { table: leakedNames.dog, column: 'dog_id' },
] as const

export async function lookupLeaked(table: string) {
  const target = leakedTargets.find(row => row.table === table)
  if (!target) throw new Error()
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1`, [1])
}
