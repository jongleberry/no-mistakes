import { query, openSession } from '@example/db'
import { unknown } from './missing.mjs'

export function external(run) {
  return run('SELECT id FROM books OFFSET 1 FOR UPDATE')
}
function alsoExported(run) {
  return run('SELECT id FROM books OFFSET 2 FOR UPDATE')
}
export { alsoExported }
function escaped(run) {
  return run('SELECT id FROM books OFFSET 3 FOR UPDATE')
}
const alias = escaped
alias(unknown)
function mixed(run) {
  return run('SELECT id FROM books OFFSET 4 FOR UPDATE')
}
mixed(unknown)
function reassigned(run) {
  run = unknown
  return run('SELECT id FROM books OFFSET 5 FOR UPDATE')
}
function conditional(run) {
  return run('SELECT id FROM books OFFSET 6 FOR UPDATE')
}
function optional(run) {
  return run('SELECT id FROM books OFFSET 7 FOR UPDATE')
}
function shadowed(run) {
  return run('SELECT id FROM books OFFSET 8 FOR UPDATE')
}
function other(query) {
  shadowed(query)
}
other(unknown)

export async function exercise(flag) {
  await using tx = await openSession()
  external(tx)
  alsoExported(tx)
  escaped(tx)
  mixed(tx)
  reassigned(tx)
  conditional(tx)
  conditional(flag ? tx : unknown)
  optional(tx)
  optional?.(unknown)
  shadowed(tx)
  unknown(tx)
}

function text(value) { return query(value) }
text('SELECT id FROM books OFFSET 1 FOR UPDATE')
text(unknown())
function field(input) {
  const alias = input
  alias.text = unknown()
  return query(input.text)
}
field({ text: 'SELECT id FROM books OFFSET 1 FOR UPDATE' })
function computed(input) { return query(input.text) }
computed({ ['text']: 'SELECT id FROM books OFFSET 1 FOR UPDATE' })
function optionalField(input) { return query(input?.text) }
optionalField({ text: 'SELECT id FROM books OFFSET 1 FOR UPDATE' })
function choose(input) { return input }
query(choose(unknown()))
function changed(input) {
  input = unknown()
  return query(input)
}
changed('SELECT id FROM books OFFSET 1 FOR UPDATE')
function variable(value) { return query(value) }
variable('SELECT id FROM books OFFSET 1 FOR UPDATE')
variable('SELECT 2')
function spread(value) { return query(value) }
spread(...unknown())

async function opaque(task) {
  await using tx = await openSession()
  return task(tx)
}
opaque(run => run('SELECT id FROM books OFFSET 1 FOR UPDATE'))
opaque(unknown)
async function overwritten(task) {
  await using tx = await openSession()
  task = unknown
  return task(tx)
}
overwritten(run => run('SELECT id FROM books OFFSET 1 FOR UPDATE'))
async function sometimes(task) {
  await using tx = await openSession()
  task(tx)
  task(unknown)
}
sometimes(run => run('SELECT id FROM books OFFSET 1 FOR UPDATE'))
async function lost(task) {
  await using tx = await openSession()
  return task(tx)
}
const callback = run => run('SELECT id FROM books OFFSET 1 FOR UPDATE')
lost(callback)
unknown(callback)
query('SELECT 1 OFFSET 99')

async function published(task) {
  await using tx = await openSession()
  return task(tx)
}
export const publicTask = run => run('SELECT 1 OFFSET 100')
published(publicTask)
async function incomplete(task) {
  await using tx = await openSession()
  return task(tx)
}
incomplete(run => unknown(run))
function localOnly(run) { return run('SELECT 1 OFFSET 101') }
function withShadow(openSession) {
  const tx = openSession()
  localOnly(tx)
}
withShadow(unknown)
localOnly(query)
function optionalText(sql) { return query?.(sql) }
optionalText('SELECT 1 OFFSET 102')
function optionalTask(task) { return task?.(query) }
optionalTask(run => run('SELECT 1 OFFSET 103'))
function changedTask(task) { return task(query) }
changedTask(run => {
  run = unknown
  return run('SELECT 1 OFFSET 104')
})
function selected() { return unknown() ? 'SELECT 1 OFFSET 105' : 'SELECT 2' }
query(selected())

function forward(task) { return task(query) }
const privateTask = run => run('SELECT 1 OFFSET 106')
forward(privateTask)
function constant() { return 'SELECT 1 OFFSET 107' }
query(constant())

function nested(run) {
  function inner(run) { return run('SELECT 1 OFFSET 108') }
  return inner(unknown)
}
nested(query)
function viaAlias(run) { return run('SELECT 1 OFFSET 109') }
const client = query
viaAlias(client)
function unstable(run) { return run('SELECT 1 OFFSET 110') }
let session = openSession()
unstable(session)
session = unknown
function missingCaller(run) { return run('SELECT 1 OFFSET 111') }
missingCaller(query)
missingCaller()
function indirect(task) { return task(query) }
indirect(run => unknown({ run }))
function optionalCallback(task) { return task(query) }
optionalCallback(run => run?.('SELECT 1 OFFSET 112'))
function branching(task) { return task(query) }
branching(unknown() ? run => run('SELECT 1 OFFSET 113') : unknown)
function wrongOwner(task) { return task(unknown) }
wrongOwner(run => run('SELECT 1 OFFSET 114'))
function defaulted(task) { return task(query) }
defaulted((run = unknown) => run('SELECT 1 OFFSET 115'))
function typed(run) { return run('SELECT 1 OFFSET 116') }
import type { query as typeOnly } from '@example/db'
typed(typeOnly)
