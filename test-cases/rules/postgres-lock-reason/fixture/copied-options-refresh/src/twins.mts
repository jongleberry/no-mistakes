import { beginTransaction, type Client, type TransactionQuery } from '@app/db'
import { opaqueHelper } from '@app/opaque'
import { loadAccount, type LedgerOptions } from './helpers/load-account.mts'
import { lockedLedger } from './helpers/locked-ledger.mts'
import { persistLedger } from './helpers/persist-ledger.mts'

declare function makeQuery(): TransactionQuery
declare function makeOptions(query: TransactionQuery): LedgerOptions
declare function escapeQuery(query: TransactionQuery): string

// Spread after query that can replace query.
export async function spreadOtherAfterQuery(
  id: string,
  query: TransactionQuery,
  other: LedgerOptions,
) {
  const options = { query, ...other }
  await loadAccount(id, options)
}

export async function restWithoutQueryAfterQuery(
  id: string,
  { expectedId, ...rest }: { query?: TransactionQuery; expectedId?: string },
  query: TransactionQuery,
) {
  const options = { query, ...rest }
  await loadAccount(id, options)
}

export async function copiedUnexcludedSpreadAfterQuery(
  id: string,
  other: LedgerOptions,
  query: TransactionQuery,
) {
  const copied = { ...other, expectedId: id }
  const options = { query, ...copied }
  await loadAccount(id, options)
}

export async function unknownSpreadBuiltAfterQuery(
  id: string,
  input: { defaults?: LedgerOptions },
  query: TransactionQuery,
) {
  const unknown = { ...input.defaults, expectedId: id }
  const options = { query, ...unknown }
  await loadAccount(id, options)
}

// Later spread or unknown query at call site.
export async function callSiteLaterSpread(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
  other: LedgerOptions,
) {
  const options = { ...rest, query }
  await persistLedger(id, { ...options, query, ...other })
}

export async function callSiteUnknownQuery(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
) {
  const options = { ...rest, query }
  await persistLedger(id, { ...options, query: makeQuery() })
}

// Escape inside non-executor field or unknown spread before query.
export async function escapeInNonExecutorField(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
) {
  const options = { ...rest, query, expectedId: escapeQuery(query) }
  await loadAccount(id, options)
}

export async function escapeInUnknownSpreadBeforeQuery(
  id: string,
  query: TransactionQuery,
) {
  const options = { ...makeOptions(query), query }
  await loadAccount(id, options)
}

// Direct mutation, deletion, return, and opaque helper escape.
export async function mutatedQueryOption(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
  other: TransactionQuery,
) {
  const options = { ...rest, query }
  options.query = other
  await loadAccount(id, options)
}

export async function deletedQueryOption(
  id: string,
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
) {
  const options = { ...rest, query }
  delete options.query
  await loadAccount(id, options)
}

export async function returnedOptions(
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
) {
  const options = { ...rest, query }
  return options
}

export async function opaqueOptionsCall(
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
) {
  const options = { ...rest, query }
  await opaqueHelper(options)
}

// Unreasoned FOR UPDATE through copied and second-copied options.
export async function lockViaCopiedOptions(
  { query, ...rest }: { query: TransactionQuery; expectedId?: string; client?: Client },
) {
  const options = { ...rest, query }
  await lockedLedger(options)
}

export async function lockViaSecondCopy(
  { query, ...rest }: { query: TransactionQuery; expectedId?: string },
) {
  const options = { ...rest, query }
  const second = { ...options, capture: false }
  await lockedLedger(second)
}

// Callers so helper summaries are evaluated at transaction sites.
export async function callAllTwins(
  id: string,
  other: LedgerOptions,
  otherQuery: TransactionQuery,
) {
  await using query = await beginTransaction()
  await spreadOtherAfterQuery(id, query, other)
  await restWithoutQueryAfterQuery(id, other, query)
  await copiedUnexcludedSpreadAfterQuery(id, other, query)
  await unknownSpreadBuiltAfterQuery(id, {}, query)
  await callSiteLaterSpread(id, { query }, other)
  await callSiteUnknownQuery(id, { query })
  await escapeInNonExecutorField(id, { query })
  await escapeInUnknownSpreadBeforeQuery(id, query)
  await mutatedQueryOption(id, { query }, otherQuery)
  await deletedQueryOption(id, { query })
  await returnedOptions({ query })
  await opaqueOptionsCall({ query })
  await lockViaCopiedOptions({ query })
  await lockViaSecondCopy({ query })
  await query.commit()
}

// Opening-function second copy passed to opaque helper followed by query.query.
export async function openedSecondCopyOpaque(id: string, options: LedgerOptions = {}) {
  await using query = await beginTransaction()
  const opts = { ...options, query }
  const next = { ...opts, capture: false }
  await opaqueHelper(next)
  await query.query('SELECT 1')
  await query.commit()
}

// Spread-built options with query.query assignment twin.
export async function methodQueryReassigned(
  id: string,
  options: LedgerOptions = {},
) {
  if (!options.query) return
  options.query.query = makeQuery()
  await options.query.query('SELECT 1')
}

export async function callMethodQueryReassigned(id: string) {
  await using query = await beginTransaction()
  await methodQueryReassigned(id, { query })
  await query.commit()
}
