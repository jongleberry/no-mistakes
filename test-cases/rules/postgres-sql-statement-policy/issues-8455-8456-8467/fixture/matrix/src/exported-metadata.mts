export const importedParents = [
  { table: 'ledgers', retentionDays: 30, priority: -1, active: true, archivedAt: null },
  { table: 'ledger_chunks', retentionDays: +60, priority: 2, active: false, archivedAt: null },
] as const

export const importedProviders = [
  { name: 'alpha', table: 'alpha_accounts', mode: 'uuid', weight: 1, enabled: true, deletedAt: null },
  { name: 'beta', table: 'beta_accounts', mode: 'none', weight: 2, enabled: false, deletedAt: null },
  { name: 'gamma', table: 'gamma_accounts', mode: 'default', weight: -3, enabled: true, deletedAt: null },
] as const

const providerList = ['alpha', 'beta', 'gamma'] as const
export type ImportedProvider = (typeof providerList)[number]

export const nonConstExportedParents = [
  { table: 'ledgers', retentionDays: 30, active: true, archivedAt: null },
  { table: 'ledger_chunks', retentionDays: 60, active: false, archivedAt: null },
]

export const nestedObjectExportedParents = [
  { table: 'ledgers', meta: { days: 30 } },
  { table: 'ledger_chunks', meta: { days: 60 } },
] as const

declare function exportedRuntimeDays(): number
export const runtimeExportedParents = [
  { table: 'ledgers', retentionDays: exportedRuntimeDays() },
  { table: 'ledger_chunks', retentionDays: 60 },
] as const
