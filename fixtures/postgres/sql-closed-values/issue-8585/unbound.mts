import { read } from 'db'
import { tables } from './unbound-config.mts'
register(tables.filter(t => t.enabled))
const enabled = tables.filter(t => t.enabled)
export async function page(name: string) {
  const target = enabled.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM retained_${target.name}`)
}
