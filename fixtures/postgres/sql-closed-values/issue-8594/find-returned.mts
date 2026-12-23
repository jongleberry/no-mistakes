import { read } from 'db'
const names = ['a', 'b'] as const
export async function run(wanted: string) {
  const row = names.find(name => name === wanted)
  if (!row) throw new Error()
  const picked = names.filter(name => name === row)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${picked.map(exists).join(' OR ')}) AS pending`)
}
