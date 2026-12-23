import { read } from 'db'
import { tables } from './derived-unset-rows.mts'
const kept = tables.filter(t => !t.days)
export async function page(name: string) {
  const target = kept.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM derived_unset_${target.name}`)
}
