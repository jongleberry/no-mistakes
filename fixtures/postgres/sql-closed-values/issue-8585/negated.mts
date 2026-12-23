import { read } from 'db'
import { tables } from './negated-config.mts'
const disabled = tables.filter(t => !t.enabled)
export async function page(name: string) {
  const target = disabled.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM retained_${target.name}`)
}
