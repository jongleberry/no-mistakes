import type { TransactionQuery } from '@example/db'

const parents = [
  { table: 'ledgers', retentionDays: 30, archivedAt: null },
  { table: 'ledger_chunks', retentionDays: 60, archivedAt: null },
] as const

const providers = [
  { name: 'alpha', table: 'alpha_accounts' },
  { name: 'beta', table: 'beta_accounts' },
  { name: 'gamma', table: 'gamma_accounts' },
] as const

const providerNames = ['alpha', 'beta', 'gamma'] as const
type ProviderName = (typeof providerNames)[number]

export async function revealedOffsetInMetadataFind(query: TransactionQuery, table: string) {
  const parent = parents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  return query(`SELECT id FROM ${parent.table} ORDER BY id LIMIT 10 OFFSET 5`, [])
}

export async function revealedOffsetInNestedTernaryArm(query: TransactionQuery, name: string) {
  const p = providers.find(c => c.name === name)
  if (!p) throw new Error('missing')
  return query(
    `SELECT id FROM ${p.table} ORDER BY id ${p.name === 'beta' ? 'LIMIT 10' : p.name === 'gamma' ? 'LIMIT 10 OFFSET 5' : 'LIMIT 5'}`,
    [],
  )
}

export async function revealedMissingOrderInOptionalFilterLock(
  query: TransactionQuery,
  provider: ProviderName,
  ids: string[],
  accountId?: string,
) {
  const filter = accountId ? 'AND account_id = $2::uuid' : ''
  return query(
    `SELECT id FROM ${provider}_accounts WHERE id = ANY($1::uuid[]) ${filter} FOR UPDATE`,
    accountId ? [ids, accountId] : [ids],
  )
}
