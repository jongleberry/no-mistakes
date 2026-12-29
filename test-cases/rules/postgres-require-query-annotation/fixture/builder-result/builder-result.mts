import sql from 'sql-template-strings'
import { read } from '@bench/db'

function ledger(size: number) {
  const stmt = sql`/* ledger */ SELECT amount FROM ledger LIMIT ${size}`
  return { stmt, size }
}
function missing() {
  const stmt = sql`SELECT amount FROM ledger`
  return { stmt }
}
function replaced() {
  const stmt = sql`/* ledger */ SELECT amount FROM ledger`
  return { stmt, stmt: missing() }
}
function mixed(extra: object) {
  const stmt = sql`/* ledger */ SELECT amount FROM ledger`
  return { stmt, ...extra }
}
export function page(size: number) {
  const { stmt } = ledger(size)
  return read(stmt)
}
export function unchecked() {
  const { stmt } = missing()
  return read(stmt)
}
export function duplicate() {
  const { stmt } = replaced()
  return read(stmt)
}
export function spread(extra: object) {
  const { stmt } = mixed(extra)
  return read(stmt)
}
