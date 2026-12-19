import { query } from '@example/db'

export function read(key: string, stop: boolean) {
  switch (key) {
    case 'a_votes':
    case 'b_votes':
      if (stop) break
      return
    default: throw new Error()
  }
  return query(`SELECT id FROM ${key} ${key === 'a_votes' ? 'LIMIT 1' : ''}`)
}
