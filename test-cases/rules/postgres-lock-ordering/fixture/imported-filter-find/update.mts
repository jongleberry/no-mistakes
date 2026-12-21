import { write } from '@example/db'
import { vessels as tables } from './catalog.mts'

const batch = tables.filter(name => name !== 'barges')
export async function update(name: (typeof batch)[number]) {
  const table = batch.find(entry => entry === name)
  if (!table) throw new Error()
  await write(`UPDATE ${table} SET x = $1 WHERE id = $2 ${table === 'rafts' ? 'AND retired_at IS NULL' : ''}`, [1, 2])
}
