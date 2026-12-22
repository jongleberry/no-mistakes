import type { TransactionQuery } from '@example/db'
import type { ImportedProvider } from './exported-metadata.mts'

const providers = ['alpha', 'beta', 'gamma'] as const
type Provider = (typeof providers)[number]

const metaProviders = [
  { name: 'alpha', table: 'alpha_accounts', retentionDays: 30, active: true, archivedAt: null },
  { name: 'beta', table: 'beta_accounts', retentionDays: 60, active: false, archivedAt: null },
  { name: 'gamma', table: 'gamma_accounts', retentionDays: 90, active: true, archivedAt: null },
] as const

const providers32 = [
  'p00', 'p01', 'p02', 'p03', 'p04', 'p05', 'p06', 'p07',
  'p08', 'p09', 'p10', 'p11', 'p12', 'p13', 'p14', 'p15',
  'p16', 'p17', 'p18', 'p19', 'p20', 'p21', 'p22', 'p23',
  'p24', 'p25', 'p26', 'p27', 'p28', 'p29', 'p30', 'p31',
] as const

export async function lockConstOptionalFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    accountId ? [now, accountId] : [now],
  )
}

export async function lockInlineOptionalFilter(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${accountId ? 'AND id = $2::uuid' : ''} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    accountId ? [now, accountId] : [now],
  )
}

export async function lockCorrelatedOptionalFilters(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
) {
  const hasAccount = Boolean(accountId)
  const col = hasAccount ? 'id, account_id' : 'id'
  const filter = hasAccount ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT ${col} FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    accountId ? [now, accountId] : [now],
  )
}

export async function lockTwoIndependentOptionalFilters(
  query: TransactionQuery,
  provider: Provider,
  now: Date,
  accountId?: string,
  onlyActive?: boolean,
) {
  const f1 = accountId ? 'AND id = $2::uuid' : ''
  const f2 = onlyActive ? 'AND active = true' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${f1} ${f2} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}

export async function lockImportedUnionWithOptionalFilter(
  query: TransactionQuery,
  provider: ImportedProvider,
  now: Date,
  accountId?: string,
) {
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    accountId ? [now, accountId] : [now],
  )
}

export async function lockAllThreeShapesCombined(
  query: TransactionQuery,
  name: string,
  now: Date,
  accountId?: string,
) {
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT ${p.name === 'beta' ? 'user_id' : p.name === 'gamma' ? 'id, handle' : 'id, user_id'} FROM ${p.table} WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    accountId ? [now, accountId] : [now],
  )
}

export async function lockAtCap64(
  query: TransactionQuery,
  provider: (typeof providers32)[number],
  now: Date,
  accountId?: string,
) {
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    accountId ? [now, accountId] : [now],
  )
}

export async function lockFindWithUnrelatedCondition(
  query: TransactionQuery,
  name: string,
  now: Date,
  accountId?: string,
  includeArchived = false,
) {
  let hasAccount = false
  if (accountId) {
    hasAccount = true
  }
  const p = metaProviders.find(c => c.name === name)
  if (!p) throw new Error('missing')
  const filter = hasAccount || includeArchived ? 'AND id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${p.table} WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`,
    [now],
  )
}
