import { read } from 'db'
const names = ['a', 'b'] as const
export async function excluding(scope?: (typeof names)[number]) {
  const selected = names.filter(name => name !== scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function required(scope: (typeof names)[number]) {
  const selected = names.filter(name => name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function inline(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(name => `EXISTS (SELECT 1 FROM ${name}_items)`).join(' OR ')}) AS pending`)
}
export async function mayBeEmpty(scope?: (typeof names)[number]) {
  const selected = names.filter(name => name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function textScope(scope?: string) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function untyped(scope) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function unknownPredicate(scope?: (typeof names)[number]) {
  const selected = names.filter(name => allowed(name))
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function pushed(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  selected.push(more())
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function passed(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  register(selected)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function reassigned(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  scope = next()
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function otherHole(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: string) => `EXISTS (SELECT 1 FROM ${name}_items WHERE id = ${other})`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function indexPaster(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: string, index: number) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
export async function separator(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || name === scope)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(separator)}) AS pending`)
}
export async function fieldOfItem(scope?: (typeof names)[number]) {
  const selected = names.filter(name => !scope || !name.length)
  const exists = (name: (typeof names)[number]) => `EXISTS (SELECT 1 FROM ${name}_items)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`)
}
