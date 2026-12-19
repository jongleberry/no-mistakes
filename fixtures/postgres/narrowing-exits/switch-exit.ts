import { query } from '@example/db'

export function read(key: string) {
  switch (key) {
    case 'a_votes': break
    case 'b_votes':
    case 'c_votes': return
    case 'other': throw new Error()
    default: throw new Error()
  }
  return query(`SELECT id FROM ${key} ${key === 'a_votes' ? 'LIMIT 1' : ''}`)
}
