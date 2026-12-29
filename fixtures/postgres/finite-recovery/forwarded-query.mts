import { query } from 'db'
import { bins } from './forwarded.mts'
export function collect() {
  return query(`${bins.map(bin => `SELECT id FROM ${bin}`).join(' UNION ALL ')}`)
}
