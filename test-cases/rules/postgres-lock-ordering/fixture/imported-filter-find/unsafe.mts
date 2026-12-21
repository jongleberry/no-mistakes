import { write } from '@example/db'
import { vessels } from './catalog.mts'

const unchecked = vessels.filter(entry => entry !== 'rafts')
export async function unguarded(name: string) {
  const table = unchecked.find(entry => entry === name)
  await write(`UPDATE ${table} SET x = 1`)
}

const changed = vessels.filter(entry => entry !== 'rafts')
export async function mutated(name: string) {
  changed.push('skiffs')
  const table = changed.find(entry => entry === name)
  if (!table) throw new Error()
  await write(`UPDATE ${table} SET x = 2`)
}
