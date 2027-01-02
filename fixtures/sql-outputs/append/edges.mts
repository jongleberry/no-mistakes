import sql, {type SQLStatement as Statement} from 'sql-template-strings'
import {h as fragment} from './helpers.mts'
import {read} from 'db'
function run(flag: boolean) {
  const q = sql`SELECT 1 WHERE `.append(fragment())
  const alias = q
  read(`WITH x AS (${alias.text}) SELECT * FROM x`)
  read(q?.text)
  read(flag ? q.text : 'SELECT 2')
  read(q.values)
  let changed = q
  changed = sql`SELECT 3`
  read(changed.text)
}
function mutate(q: Statement, flag: boolean) {
  const alias = q
  alias.append(fragment())
  if (flag) q.append(fragment())
  q?.append(fragment())
  q = sql`SELECT 4`
  q.append(fragment())
}
function shadow(q: Statement, fragment: () => string) {
  q.append(fragment())
  { const q = sql`SELECT 5`; q.append(fragment()) }
}
function other(q: any) { q.append(fragment()) }
