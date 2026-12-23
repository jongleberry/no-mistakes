import { read } from 'db'
import { names } from './strings-list.mts'
const kept = names.filter(name => !name.length)
export async function page(key: string) {
  const target = kept.find(name => name === key)
  if (!target) throw new RangeError(key)
  return read(`SELECT id FROM strings_${target}`)
}
