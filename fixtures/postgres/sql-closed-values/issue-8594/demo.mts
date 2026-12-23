import { read } from 'db'
const names=['a','b'] as const
export function pending(scope?: (typeof names)[number]){
  const selected=names.filter(name=>!scope || name===scope)
  const exists=(name:typeof names[number])=>`EXISTS (SELECT 1 FROM ${name}_items WHERE id=$1)`
  return read(`SELECT (${selected.map(exists).join(' OR ')}) AS pending`,[1])
}
