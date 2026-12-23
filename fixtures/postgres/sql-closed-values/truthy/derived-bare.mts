import { read } from 'db'
import { tables } from './derived-bare-rows.mts'
const kept = tables.filter(t => t)
export async function page(name: string) {
  const target = kept.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM derived_bare_${target.name}`)
}
