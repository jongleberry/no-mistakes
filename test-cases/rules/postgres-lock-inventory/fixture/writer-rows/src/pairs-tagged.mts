import { query, sql } from '@data-stores/psql'
import { helper, importedLock, selectRow } from './ack-sql.mts'

function dynamic(o, key) { o[key] = importedLock }
function destructured({ options }, key) { options[key] = importedLock }
function setLock(o) { o.lock = importedLock }
function second(unused, o) { setLock(o) }

export async function named() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  function write(o) { o.lock = importedLock }
  write(other.options)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function nested() {
  const row = await query(selectRow())
  row.options.a.lock = importedLock
  await query(helper(row.options.a.lock)) // GAP

  const other = await query(selectRow())
  function write(o) { o.a.lock = importedLock }
  write(other.options)
  await query(helper(other.options.a.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function computed(key) {
  const row = await query(selectRow())
  row.options[key] = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  dynamic(other.options, 'lock')
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function nestedComputed(key) {
  const row = await query(selectRow())
  row.options.a[key] = importedLock
  await query(helper(row.options.a.lock)) // GAP

  const other = await query(selectRow())
  function write(o) { o.a[key] = importedLock }
  write(other.options)
  await query(helper(other.options.a.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function alias(key) {
  const row = await query(selectRow())
  const ref = row.options; ref[key] = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  function write(o) { const ref = o; ref[key] = importedLock }
  write(other.options)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function pattern(key) {
  const row = await query(selectRow())
  const { options } = row; options[key] = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  destructured(other, 'lock')
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function assign() {
  const row = await query(selectRow())
  Object.assign(row.options, { lock: importedLock })
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  function write(o) { Object.assign(o, { lock: importedLock }) }
  write(other.options)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function remove() {
  const row = await query(selectRow())
  delete row.options.lock
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  function write(o) { delete o.lock }
  write(other.options)
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function increment() {
  const row = await query(selectRow())
  row.options.lock++
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  function write(o) { o.lock++ }
  write(other.options)
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function compound() {
  const row = await query(selectRow())
  row.options.lock ||= importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  function write(o) { o.lock ||= importedLock }
  write(other.options)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function append() {
  const row = await query(selectRow())
  row.options.push(importedLock)
  await query(helper(row.options)) // GAP

  const other = await query(selectRow())
  function write(o) { o.push(importedLock) }
  write(other.options)
  await query(helper(other.options)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function prepend() {
  const row = await query(selectRow())
  row.options.unshift(importedLock)
  await query(helper(row.options)) // GAP

  const other = await query(selectRow())
  function write(o) { o.unshift(importedLock) }
  write(other.options)
  await query(helper(other.options)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function replace() {
  const row = await query(selectRow())
  row.options.splice(0, 1, importedLock)
  await query(helper(row.options)) // GAP

  const other = await query(selectRow())
  function write(o) { o.splice(0, 1, importedLock) }
  write(other.options)
  await query(helper(other.options)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function fill() {
  const row = await query(selectRow())
  row.options.fill(importedLock)
  await query(helper(row.options)) // GAP

  const other = await query(selectRow())
  function write(o) { o.fill(importedLock) }
  write(other.options)
  await query(helper(other.options)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function numericAppend() {
  const row = await query(selectRow())
  row.options.push(3)
  await query(helper(row.options)) // CLEAN

  const other = await query(selectRow())
  function write(o) { o.push(3) }
  write(other.options)
  await query(helper(other.options)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function spread() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options)) // GAP

  const other = await query(selectRow())
  setLock(...[other.options])
  await query(helper(other.options)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function unknownPositions(args) {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  second(...args, other.options)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function nestedSpread(args) {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  second(...[...args, other.options])
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function storedSpread() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  const values = [other.options]
  setLock(...values)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function forward(key) {
  const row = await query(selectRow())
  row.options[key] = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  function wrap(o) { dynamic(o, key) }
  wrap(other.options)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function forwardPattern(key) {
  const row = await query(selectRow())
  row.options[key] = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  function wrap(o) { destructured(o, key) }
  wrap(other)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function rebind() {
  const row = await query(selectRow())
  let value = row.options; value = {}
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  function reset(o) { o = {} }
  reset(other.options)
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function exactSpread() {
  const row = await query(selectRow())
  row.options.page = 1
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  second(...[other.options, {}])
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function afterFixed(args) {
  const row = await query(selectRow())
  row.options.page = 1
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  setLock({}, ...args, other.options)
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function wrappedPattern(key) {
  const row = await query(selectRow())
  row.options[key] = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  destructured({ options: other.options }, key)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function spreadCollection() {
  const row = await query(selectRow())
  row.options[0].lock = importedLock
  await query(helper(row.options)) // GAP

  const other = await query(selectRow())
  second(...other.options)
  await query(helper(other.options)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function laterSpread(args) {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  second(...args, ...[other.options])
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function wholeObject(key) {
  const row = await query(selectRow())
  row.options[key] = importedLock
  await query(helper(row.options.page)) // GAP

  const other = await query(selectRow())
  dynamic(other.options, key)
  await query(helper(other.options.page)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function resetPattern() {
  const row = await query(selectRow())
  let { options } = row; options = {}
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  function reset({ options }) { options = {} }
  reset(other)
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function conditionalSpread(key) {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  setLock(...(key ? [other.options] : []))
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function storedUnknown(args) {
  const row = await query(selectRow())
  row.options.lock = importedLock
  await query(helper(row.options.lock)) // GAP

  const other = await query(selectRow())
  const values = [...args, other.options]
  second(...values)
  await query(helper(other.options.lock)) // GAP
  await query(helper(other.id)) // CLEAN
}

export async function storedFixed() {
  const row = await query(selectRow())
  row.options.page = 1
  await query(helper(row.options.lock)) // CLEAN

  const other = await query(selectRow())
  const fixed = [{}]
  setLock(...fixed, other.options)
  await query(helper(other.options.lock)) // CLEAN
  await query(helper(other.id)) // CLEAN
}

export async function nestedArray(args) {
  function set([o]) { o.lock = importedLock }
  const row = await query(selectRow())
  set([...[row.options]])
  await query(helper(row.options.lock)) // GAP
  const other = await query(selectRow())
  set([...args, other.options])
  await query(helper(other.options.lock)) // GAP
  const fixed = await query(selectRow())
  set([{}, ...args, fixed.options])
  await query(helper(fixed.options.lock)) // CLEAN
}

export async function insertSpread() {
  const row = await query(selectRow())
  row.options.splice(...[0, 0, importedLock])
  await query(helper(row.options)) // GAP
}

export async function rest() {
  function write(unused, ...values) { values[1].lock = importedLock }
  const row = await query(selectRow())
  write({}, row.id, row.options)
  await query(helper(row.options.lock)) // GAP
  await query(helper(row.id)) // CLEAN
}

export async function wrappedAssign(key) {
  function set(box) { Object.assign(box.target, { ...{ lock: importedLock } }) }
  function computed(box) { Object.assign(box.target, { [key]: importedLock }) }
  const row = await query(selectRow())
  set({ target: row.options })
  await query(helper(row.options.lock)) // GAP
  const other = await query(selectRow())
  computed({ target: other.options })
  await query(helper(other.options.lock)) // GAP
}

export async function dynamicOrder(key) {
  const row = await query(selectRow())
  await query(helper(row.options.lock)) // CLEAN
  row.options[key] = importedLock
  await query(helper(row.options.lock)) // GAP
}

export async function repeatedSpread() {
  const row = await query(selectRow())
  const a = []
  const b = [...a, ...a]
  const c = [...b, ...b]
  const d = [...c, ...c]
  const e = [...d, ...d]
  const f = [...e, ...e]
  const g = [...f, ...f]
  const h = [...g, ...g]
  const i = [...h, ...h]
  setLock(...[...i, ...[row.options]])
  await query(helper(row.options.lock)) // GAP
}
