// The same shapes passed to a library function inside a helper.
import { one, transaction, type TransactionQuery } from '@app/db'
import { packageSql } from '@app/queries'
import { RENAMED_LOCK } from './sql-barrel.mts'
import { JOB_EVENT, LOCK_JOBS } from './sql-text.mts'

declare function buildSql(id: string): string

const HELPER_SQL = { lock: 'SELECT id FROM jobs FOR UPDATE' }
const HELPER_EVENTS = { started: 'job.started' }

export async function callSql(tx: TransactionQuery, id: string) {
  await one(tx, buildSql(id))
}
export async function propertySql(tx: TransactionQuery) {
  await one(tx, HELPER_SQL.lock)
}
export async function heldSql(tx: TransactionQuery, id: string) {
  const prepared = buildSql(id)
  await one(tx, prepared)
}
export async function importedSql(tx: TransactionQuery) {
  await one(tx, LOCK_JOBS)
}
export async function renamedSql(tx: TransactionQuery) {
  await one(tx, RENAMED_LOCK)
}
export async function packageText(tx: TransactionQuery) {
  await one(tx, packageSql)
}
export async function templateValue(tx: TransactionQuery, id: string) {
  await one({ query: tx, label: `job ${id}`, text: HELPER_SQL.lock })
}
export async function spreadOptions(tx: TransactionQuery, extra: object) {
  await one({ ...extra, query: tx }, buildSql('jobs'))
}
export async function boundOptions(tx: TransactionQuery) {
  const bound = { query: tx }
  await one(bound, HELPER_SQL.lock)
}
export async function chosenOptions(tx: TransactionQuery, flag: boolean) {
  await one(flag ? { query: tx } : { query: tx, ids: [1] }, HELPER_SQL.lock)
}
export async function nestedOptions(tx: TransactionQuery) {
  await one({ deep: { query: tx }, total: 1 + 1 }, HELPER_SQL.lock)
}

export async function quietValues(tx: TransactionQuery, id: string) {
  await one(tx)
  await one(tx, 5)
  await one(tx, 'sp1')
  await one(tx, `sp_${id}`)
  await one(tx, id)
  await one(tx, HELPER_EVENTS.started)
  await one(tx, JOB_EVENT)
  await one({ query: tx })
}

export async function callbackSql(tx: TransactionQuery, id: string) {
  await transaction({ query: tx, label: `sp_${id}` }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

class HelperStatements {
  static lock = 'SELECT id FROM jobs FOR UPDATE'
}
export async function staticSql(tx: TransactionQuery) {
  await one(tx, HelperStatements.lock)
}
