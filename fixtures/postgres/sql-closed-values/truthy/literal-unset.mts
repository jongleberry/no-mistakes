import { read } from 'db'
import { tables } from './literal-unset-rows.mts'
const kept = tables.filter(t => !t.days)
export async function page(name: string) {
  const target = kept.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM literal_unset_${target.name}`)
}
