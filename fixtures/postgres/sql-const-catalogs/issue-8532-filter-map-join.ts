import { read } from '@data-stores/psql'

const targets = [
  { table: 'cats', column: 'cat_id' },
  { table: 'dogs', column: 'dog_id' },
] as const

export async function union2() {
  return read(
    `SELECT * FROM (${targets.filter(t => t.column).map(t => `SELECT id FROM ${t.table}`).join(' UNION ALL ')}) u ORDER BY id`,
    [],
  )
}

// Clean twin with empty-string entry filtered out
const partialTargets = [
  { table: 'cats', column: 'cat_id' },
  { table: 'skip_me', column: '' },
] as const

export async function unionFiltered() {
  return read(
    `SELECT * FROM (${partialTargets.filter(t => t.column).map(t => `SELECT id FROM ${t.table}`).join(' UNION ALL ')}) u ORDER BY id`,
    [],
  )
}

// Losing twin 1: mutated array
const mutatedTargets = [{ table: 'cats', column: 'cat_id' }]
mutatedTargets.push({ table: 'dogs', column: 'dog_id' })

export async function unionMutated() {
  return read(
    `SELECT * FROM (${mutatedTargets.filter(t => t.column).map(t => `SELECT id FROM ${t.table}`).join(' UNION ALL ')}) u ORDER BY id`,
    [],
  )
}

// Losing twin 2: non-primitive filter return (object)
export async function unionObjectFilter() {
  return read(
    `SELECT * FROM (${targets.filter(t => t).map(t => `SELECT id FROM ${t.table}`).join(' UNION ALL ')}) u ORDER BY id`,
    [],
  )
}

// Losing twin 3: external targets parameter
export async function unionExternal(ext: ReadonlyArray<{ table: string; column: string }>) {
  return read(
    `SELECT * FROM (${ext.filter(t => t.column).map(t => `SELECT id FROM ${t.table}`).join(' UNION ALL ')}) u ORDER BY id`,
    [],
  )
}
