import { beginTransaction, type Client, type TransactionQuery } from '@app/db'
import {
  loadAccount,
  loadAccountNegatedTernary,
  loadAccountTernary,
  loadAccountViaDb,
  type LedgerOptions,
} from './helpers/load-account.mts'
import { persistLedger, persistLedgerDestructured } from './helpers/persist-ledger.mts'
import { stampEntry, stampEntryMethod } from './helpers/stamp-entry.mts'
import { trimExpired, trimExpiredAlias } from './helpers/trim-expired.mts'

type InputOptions = {
  query?: TransactionQuery
  expectedId?: string
  client?: Client
  capture?: boolean
  defaults?: { expectedId?: string }
}

declare function getDefaults(): { expectedId?: string }
declare const skipCapture: boolean

// Exact shape from the report: spread before query, options reused and copied.
export async function syncLedger(id: string, options: LedgerOptions = {}) {
  const existing = options.query
  if (!existing) {
    await using query = await beginTransaction()
    const result = await syncLedgerInTransaction(id, { query })
    await query.commit()
    return result
  }
  return syncLedgerInTransaction(id, { ...options, query: existing })
}

async function syncLedgerInTransaction(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const options = { ...rest, query }
  const row = await loadAccount(id, options)
  await stampEntry(query, id)
  await trimExpired(id, options)
  await persistLedger(row, { ...options, capture: false })
}

// Helper fallback and .query() method variations.
export async function syncWithDbFallback(id: string, options: LedgerOptions = {}) {
  const existing = options.query
  if (!existing) {
    await using query = await beginTransaction()
    await syncWithDbFallbackInTx(id, { query })
    await query.commit()
    return
  }
  await syncWithDbFallbackInTx(id, { ...options, query: existing })
}

async function syncWithDbFallbackInTx(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const options = { ...rest, query }
  const row = await loadAccountViaDb(id, options)
  await loadAccountTernary(id, options)
  await loadAccountNegatedTernary(id, options)
  await stampEntryMethod(query, id)
  await trimExpiredAlias(id, options)
  await persistLedgerDestructured(row, { ...options, capture: false })
}

// Property order: query before rest (rest excludes query).
export async function syncQueryBeforeRest(id: string, options: LedgerOptions = {}) {
  const existing = options.query
  if (!existing) {
    await using query = await beginTransaction()
    await syncQueryBeforeRestInTx(id, { query })
    await query.commit()
    return
  }
  await syncQueryBeforeRestInTx(id, { ...options, query: existing })
}

async function syncQueryBeforeRestInTx(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const options = { query, ...rest }
  const row = await loadAccount(id, options)
  await trimExpired(id, options)
  await persistLedger(row, { ...options, query })
}

// Multiple destructured fields, renamed query, and body destructuring.
export async function syncRenamedAndBody(id: string, options: LedgerOptions = {}) {
  const existing = options.query
  if (!existing) {
    await using query = await beginTransaction()
    await syncMultiDestructure(id, { query })
    await syncRenamed(id, { query })
    await syncBodyDestructure(id, { query })
    await syncCopiedRest(id, { query })
    await query.commit()
    return
  }
  await syncMultiDestructure(id, { ...options, query: existing })
}

async function syncMultiDestructure(
  id: string,
  { query, expectedId, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const options = { query, expectedId, ...rest }
  const row = await loadAccount(id, options)
  await persistLedger(row, options)
}

async function syncRenamed(
  id: string,
  { query: tx, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const options = { ...rest, query: tx }
  const row = await loadAccount(id, options)
  await persistLedger(row, { ...options, capture: false })
}

async function syncBodyDestructure(
  id: string,
  input: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const { query, ...rest } = input
  const options = { ...rest, query }
  const row = await loadAccount(id, options)
  await persistLedger(row, options)
}

async function syncCopiedRest(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const copiedRest = { ...rest, expectedId: id }
  const options = { query, ...copiedRest }
  const row = await loadAccount(id, options)
  await persistLedger(row, options)
}

// Non-identifier fields, non-identifier unknown spread before query, member read
// after helper call, and named second copy.
export async function syncNonIdentAndSecondCopy(
  id: string,
  input: InputOptions = {},
) {
  const existing = input.query
  if (!existing) {
    await using query = await beginTransaction()
    await syncNonIdentInTx(id, { query }, input)
    await query.commit()
    return
  }
  await syncNonIdentInTx(id, { ...input, query: existing }, input)
}

async function syncNonIdentInTx(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
  input: InputOptions,
) {
  const withDefaults = { ...getDefaults(), ...input.defaults, query }
  const withCallSpread = { ...getDefaults(), query }
  const row = await loadAccount(id, withDefaults)
  await loadAccount(id, withCallSpread)
  if (!row || (withDefaults.expectedId && withDefaults.expectedId !== row.id)) {
    return
  }
  const options = { ...rest, query, expectedId: row.id, capture: !skipCapture }
  const first = await loadAccount(id, options)
  if (!first || (options.expectedId && options.expectedId !== first.id)) {
    return
  }
  const second = { ...options, capture: false }
  await persistLedger(first, second)
}

// Opening-function second copies (named and inline) followed by query.query.
export async function syncOpenedSecondCopies(id: string, options: LedgerOptions = {}) {
  await using query = await beginTransaction()
  const opts = { ...options, query }
  const next = { ...opts, capture: false }
  await loadAccount(id, opts)
  await persistLedger(id, next)
  await persistLedger(id, { ...opts, capture: false })
  await query.query('SELECT 1')
  await query.commit()
}
