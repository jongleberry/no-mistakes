import { read } from 'db'
const names = ['a', 'b'] as const
export async function run(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  selected.map((name, index, all) => {
    all[index] = 'users'
    return name
  }).join()
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
