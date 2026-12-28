import { query, sql } from '@data-stores/psql'
import { helper, importedLock, selectRow } from './ack-sql.mts'

export async function readAlias() {
  const row = await query(selectRow())
  row.options.lock = importedLock
  const r = row
  await query(helper(r.options)) // GAP
}

export async function writeAlias() {
  const row = await query(selectRow())
  const r = row
  r.options.lock = importedLock
  await query(helper(row.options)) // GAP
}

export async function chain() {
  const row = await query(selectRow())
  const r = row
  const options = r.options
  const alias = options
  alias.settings.lock = importedLock
  const other = row
  await query(helper(other.options.settings)) // GAP
  await query(helper(other.options.settings.page)) // GAP
  await query(helper(other.options.page)) // CLEAN
}

export async function plain() {
  const row = await query(selectRow())
  const r = row
  const alias = r
  alias.options.lock = 1
  await query(helper(row.options)) // CLEAN
  await query(helper(r.options)) // GAP
}

export async function destructuredObject() {
  const row = await query(selectRow())
  const { options } = row
  options.lock = importedLock
  await query(helper(row.options)) // GAP
}

export async function destructuredArray() {
  const rows = await query(selectRow())
  const [first] = rows
  first.options.lock = importedLock
  await query(helper(rows[0].options)) // GAP
}

function setLock(options) {
  options.lock = importedLock
}

function setRowLock(row) {
  row.options.lock = importedLock
}

export async function propertySetter() {
  const row = await query(selectRow())
  setLock(row.options)
  await query(helper(row.options)) // GAP
  await query(helper(row.id)) // CLEAN
}

export async function rowSetter() {
  const row = await query(selectRow())
  setRowLock(row)
  await query(helper(row.options)) // GAP
}

export async function assignLock() {
  const row = await query(selectRow())
  Object.assign(row.options, { lock: importedLock })
  await query(helper(row.options)) // GAP
}

export async function unknownEffect(mutate) {
  const row = await query(selectRow())
  const options = row.options
  mutate(options)
  await query(helper(row.options)) // GAP
}

export async function siblingBeforeEscape() {
  const row = await query(selectRow())
  const settings = row.options.settings
  settings.lock = importedLock
  await query(helper(row.options.settings.page)) // CLEAN
}

export async function plainAliasBeforeEscape() {
  const row = await query(selectRow())
  const r = row
  r.options.lock = 1
  await query(helper(r.options)) // CLEAN
}

export async function parentAfterCall(mutate) {
  const row = await query(selectRow())
  mutate(row.options.settings)
  await query(helper(row.options)) // GAP
}

export async function straightAfter() {
  const row = await query(selectRow())
  await query(helper(row.options)) // CLEAN
  setLock(row.options)
}

export async function loopAfter(again) {
  const row = await query(selectRow())
  while (again()) {
    await query(helper(row.options)) // GAP
    setLock(row.options)
  }
}

export async function loopBefore(again) {
  const row = await query(selectRow())
  while (again()) {
    setLock(row.options)
    await query(helper(row.options)) // GAP
  }
}

export async function deferredRead() {
  const row = await query(selectRow())
  async function read() {
    await query(helper(row.options)) // GAP
  }
  setLock(row.options)
  await read()
}

export async function deferredWrite() {
  const row = await query(selectRow())
  write()
  await query(helper(row.options)) // GAP
  function write() {
    setLock(row.options)
  }
}

export async function capturedBefore() {
  const row = await query(selectRow())
  setLock(row.options)
  const read = async () => {
    await query(helper(row.options)) // GAP
  }
  await read()
}

export async function wrappedObject(mutate) {
  const row = await query(selectRow())
  mutate({ target: row.options })
  await query(helper(row.options)) // GAP
}

export async function wrappedArray(mutate) {
  const row = await query(selectRow())
  mutate([row.options])
  await query(helper(row.options)) // GAP
}

export async function choice(mutate, flag) {
  const row = await query(selectRow())
  mutate(flag ? row.options : {})
  await query(helper(row.options)) // GAP
}

export async function method() {
  const row = await query(selectRow())
  row.options.apply()
  await query(helper(row.options)) // GAP
}

export async function constructor(X) {
  const row = await query(selectRow())
  new X(row.options)
  await query(helper(row.options)) // GAP
}

export async function loopSibling(again) {
  const row = await query(selectRow())
  while (again()) {
    await query(helper(row.id)) // CLEAN
    setLock(row.options)
  }
}

export async function repeatedClosure() {
  const row = await query(selectRow())
  const step = async () => {
    await query(helper(row.options)) // GAP
    setLock(row.options)
  }
  await step()
  await step()
}

export async function deferredAncestor() {
  const row = await query(selectRow())
  const read = async () => {
    await query(helper(row.options)) // GAP
  }
  setRowLock(row)
  await read()
}
