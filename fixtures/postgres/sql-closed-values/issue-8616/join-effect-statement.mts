import SQL from 'sql-template-strings'
import { read } from 'db'
function locked() {
  const query = SQL`SELECT id FROM cats`
  ;[query.append(SQL` FOR UPDATE`)].join('')
  return query
}
export const run = () => read(locked())
