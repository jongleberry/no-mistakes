import { read } from '@data-stores/psql'

const targets = [
  { table: 'cats', column: 'cat_id' },
  { table: 'dogs', column: 'dog_id' },
] as const

export async function unionOffset() {
  return read(
    `SELECT * FROM (${targets.filter(t => t.column).map(t => `SELECT id FROM ${t.table}`).join(' UNION ALL ')}) u ORDER BY id OFFSET 10`,
    [],
  )
}

const catalog = {
  cat: { table: 'cats', column: 'cat_id' },
  dog: { table: 'dogs', column: 'dog_id' },
} as const

export async function catalogOffset(input: { kind: keyof typeof catalog }) {
  const target = catalog[input.kind]
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1 OFFSET 5`, [1])
}

const names = { cat: 'cats', dog: 'dogs' } as const
const namedTargets = [
  { table: names.cat, column: 'cat_id' },
  { table: names.dog, column: 'dog_id' },
] as const

export async function propOffset(table: string) {
  const target = namedTargets.find(row => row.table === table)
  if (!target) throw new Error()
  return read(`SELECT ${target.column} FROM ${target.table} WHERE id = $1 OFFSET 3`, [1])
}
