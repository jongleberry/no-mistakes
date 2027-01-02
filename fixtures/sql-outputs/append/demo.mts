import sql, {type SQLStatement} from 'sql-template-strings'
import {h} from './helpers.mts'
import {read} from 'db'
function apply(q: SQLStatement) { q.append(h()) }
function run() {
  const q = sql`SELECT 1 WHERE `.append(h())
  read(q.text, q.values)
}
