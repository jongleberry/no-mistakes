import { read } from 'db'
import { tables } from './filtered-write-config.mts'
const enabled = tables.filter(t => t.enabled)
enabled[0].name = more()
export async function page(name: string) {
  const target = enabled.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM retained_${target.name}`)
}
