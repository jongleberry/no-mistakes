import { read } from 'db'
import { tables } from './direct-config.mts'
export async function page(name: string) {
  const target = tables.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM retained_${target.name}`)
}
