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
