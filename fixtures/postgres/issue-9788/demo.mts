import type { PoolClient, TransactionQuery } from 'db'
import { from as stream } from 'pg-copy-streams'
export function load(c: PoolClient, t: 'red' | 'blue') {
  return c.query(stream(`COPY ${t} (id) FROM STDIN`))
}
export function find(config: {table:'red'|'blue', active:boolean}) {
  const a = config.table[0]
  const clause = config.active ? ` WHERE ${a}.active` : ''
  return (q:TransactionQuery) => q(`SELECT ${a}.id FROM ${config.table} ${a}${clause} LIMIT 1`)
}
export function read(q:TransactionQuery, t:'red'|'blue') {
  return q(`SELECT id FROM ${t} LIMIT 1`)
}
export function fixed(c: PoolClient) {
  return c.query(stream('COPY red (id) FROM STDIN'))
}
export function scan(q:TransactionQuery, kind:'left'|'right', seek:boolean) {
  const key = kind === 'left' ? 'a_id' : 'b_id'
  const op = seek ? '>' : '>='
  const cte = kind === 'left' ? section('first') : 'y AS (SELECT 2)'
  return q(`WITH x AS (SELECT id FROM items WHERE ${key} ${op} $1), ${cte} SELECT * FROM x`,[1])
}
function section(mode:'first'|'next') {
  const parts = ['red','blue'].map(t=>`SELECT id FROM ${t}`)
  return `y AS (${parts.join(' UNION ALL ')} ${mode==='first'?'':' OFFSET 1'})`
}
export function page(q:TransactionQuery, pos:number) {
  const jobs = [{table:'red', keys:['k','j']},{table:'blue',keys:['x']}] as const
  const target = jobs.flatMap(({table,keys})=>keys.map(key=>({table,key})))[pos]
  if (!target) throw Error()
  return q(`SELECT ${target.key} FROM ${target.table} LIMIT 1`)
}
