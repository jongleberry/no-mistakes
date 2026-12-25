import { read } from 'db'
const names = ['a', 'b']
names.push(more())
export async function written(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
