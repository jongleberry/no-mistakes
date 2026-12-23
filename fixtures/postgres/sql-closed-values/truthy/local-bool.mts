import { read } from 'db'
const tables = [{ name: 'a', days: true }, { name: 'b', days: false }] as const
const kept = tables.filter(t => t.days)
export async function page(name: string) {
  const target = kept.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM local_bool_${target.name}`)
}
