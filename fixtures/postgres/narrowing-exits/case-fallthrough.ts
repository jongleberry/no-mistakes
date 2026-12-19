import { query } from '@example/db'

export function read(flag: number, table: 'a_votes' | 'b_votes') {
  switch (flag) {
    case 1:
      if (table === 'b_votes') break
      query(`SELECT id FROM ${table} ${table === 'a_votes' ? 'LIMIT 1' : ''}`)
    case 2:
      query(`SELECT id FROM ${table} ${table === 'a_votes' ? 'LIMIT 1' : ''}`)
      break
  }
}
