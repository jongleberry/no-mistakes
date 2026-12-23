import { read } from 'db'
import { tables } from './literal-bare-and-rows.mts'
const kept = tables.filter(row => row && row.days)
export async function page(name: string) {
  const target = kept.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM literal_bare_and_${target.name}`)
}
