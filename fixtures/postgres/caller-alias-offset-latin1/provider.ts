// Menu du café.
import { query } from '@example/db'

export const tables = [{ table: 'a_votes' }] as const

export function page(t: 'a_votes' | 'b_votes') {
  query(`SELECT * FROM ${t} LIMIT 10 OFFSET 5`)
}
