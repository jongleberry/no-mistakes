import sql from 'sql-template-strings'
import { read } from '@bench/db'
import { unknown } from './absent.mts'

function build(limit: number, extra: string) {
  const stmt = sql`/* ledger */ SELECT amount FROM ledger`.append(extra)
  return { stmt, limit, extra }
}
function selected() {
  const { stmt: page, limit, extra } = build(4, '')
  return read(page, { limit, extra }) // low: true
}
function twice() {
  const { stmt, stmt: second } = build(4, '')
  second.text = ''
  return read(stmt) // low: false
}
function optional() {
  const { stmt, limit } = build?.(4, '')
  return read(stmt) // low: false
}
function conditional(flag: boolean) {
  const { stmt, limit } = flag ? build(4, '') : unknown()
  return read(stmt) // low: false
}
function shadow(build: Function) {
  const { stmt, limit } = build(4, '')
  return read(stmt) // low: false
}
function changed() {
  let { stmt, limit } = build(4, '')
  stmt = unknown()
  return read(stmt) // low: false
}
function unavailable() {
  const { stmt, limit } = unknown()
  return read(stmt) // low: false
}
