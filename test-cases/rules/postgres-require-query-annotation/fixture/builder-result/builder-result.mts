import sql from 'sql-template-strings'
import { read } from '@bench/db'

function ledger(size: number) {
  const stmt = sql`/* ledger */ SELECT amount FROM ledger LIMIT ${size}`
  return { stmt, size }
}
function appended(size: number) {
  const stmt = sql`/* appended */ SELECT amount FROM ledger`
  stmt.append(sql` LIMIT ${size}`)
  return { stmt, size }
}
function chained(size: number) {
  const stmt = sql`/* chained */ SELECT amount FROM ledger`.append(sql` LIMIT ${size}`)
  return { stmt, size }
}
function renamed(size: number) {
  const stmt = sql`/* renamed */ SELECT amount FROM ledger`
  return { statement: stmt, size }
}
function opaqueSuffix(size: number) {
  const suffix = sql` LIMIT ${size}`
  const stmt = sql`/* opaque suffix */ SELECT amount FROM ledger`.append(suffix)
  return { stmt, size }
}
function shadowed(size: number) {
  const stmt = sql`/* shadowed */ SELECT amount FROM ledger`
  {
    const stmt = sql`SELECT unrelated`
    escapeBuilder(stmt)
  }
  return { stmt, size }
}
function conditional(size: number, flag: boolean) {
  const stmt = sql`/* conditional */ SELECT amount FROM ledger`
  if (flag) stmt.append(sql` LIMIT ${size}`)
  return { stmt, size }
}
function optional(size: number) {
  const stmt = sql`/* optional */ SELECT amount FROM ledger`
  stmt?.append(sql` LIMIT ${size}`)
  return { stmt, size }
}
function reassigned() {
  let stmt = sql`/* reassigned */ SELECT amount FROM ledger`
  stmt = sql`SELECT replacement FROM ledger`
  return { stmt }
}
function memberReassigned() {
  const stmt = sql`/* member reassigned */ SELECT amount FROM ledger`
  stmt.append = () => stmt
  return { stmt }
}
declare function escapeBuilder(value: unknown): void
function escaped() {
  const stmt = sql`/* escaped */ SELECT amount FROM ledger`
  escapeBuilder(stmt)
  return { stmt }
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
export function multi(size: number) {
  const { stmt, size: limit } = ledger(size)
  void limit
  return read(stmt)
}
export function appendedMulti(size: number) {
  const { stmt, size: limit } = appended(size)
  void limit
  return read(stmt)
}
export function chainedMulti(size: number) {
  const { stmt, size: limit } = chained(size)
  void limit
  return read(stmt)
}
export function renamedMulti(size: number) {
  const { statement: stmt, size: limit } = renamed(size)
  void limit
  return read(stmt)
}
export function shadowedMulti(size: number) {
  const { stmt, size: limit } = shadowed(size)
  void limit
  return read(stmt)
}
export function conditionalMulti(size: number, flag: boolean) {
  const { stmt, size: limit } = conditional(size, flag)
  void limit
  return read(stmt)
}
export function optionalMulti(size: number) {
  const { stmt, size: limit } = optional(size)
  void limit
  return read(stmt)
}
export function callerAppendedMulti(size: number) {
  const { stmt, size: limit } = ledger(size)
  void limit
  stmt.append(sql` OFFSET 0`)
  return read(stmt)
}
export function callerOptionalMulti(size: number) {
  const { stmt, size: limit } = ledger(size)
  void limit
  stmt?.append(sql` OFFSET 0`)
  return read(stmt)
}
export function aliasedMulti(size: number) {
  const { stmt, stmt: copy, size: limit } = ledger(size)
  void limit
  return read(stmt)
}
export function reassignedMulti() {
  const { stmt } = reassigned()
  return read(stmt)
}
export function memberReassignedMulti() {
  const { stmt } = memberReassigned()
  return read(stmt)
}
export function defaultMulti(size: number) {
  const { stmt = missing(), size: limit } = ledger(size)
  void limit
  return read(stmt)
}
export function restMulti(size: number) {
  const { stmt, ...rest } = ledger(size)
  void rest
  return read(stmt)
}
export function escapedMulti() {
  const { stmt } = escaped()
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

export function opaqueSuffixMulti(size: number) {
  const { stmt, size: limit } = opaqueSuffix(size)
  void limit
  return read(stmt)
}

export function helperLocalAppendedBoundary() {
  const { stmt } = helperAppendedBoundary()
  return read(stmt)
}
export function callerLocalAppendedBoundary() {
  const { stmt } = boundary()
  stmt.append("/* named */ SELECT 1")
  return read(stmt)
}

function boundary() {
  const stmt = sql``
  return { stmt }
}
function helperAppendedBoundary() {
  const stmt = sql``
  stmt.append("/* named */ SELECT 1")
  return { stmt }
}
