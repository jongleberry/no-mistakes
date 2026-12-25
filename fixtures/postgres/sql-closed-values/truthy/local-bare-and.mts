import { read } from 'db'
const tables = [{ name: 'a', days: 30 }, { name: 'b', days: 0 }, { name: 'c', days: null }, { name: 'd' }] as const
const kept = tables.filter(row => row && row.days)
export async function page(name: string) {
  const target = kept.find(t => t.name === name)
  if (!target) throw new RangeError(name)
  return read(`SELECT id FROM local_bare_and_${target.name}`)
}
