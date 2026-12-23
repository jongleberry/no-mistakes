import { read } from 'db'
const names = ['a', 'b'] as const
export async function indexed(scope?: (typeof names)[number]) {
  const selected = names.filter((name, index) => !scope || index === 0)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
