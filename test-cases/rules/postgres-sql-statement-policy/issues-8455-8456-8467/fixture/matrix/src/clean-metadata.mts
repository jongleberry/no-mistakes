import { query, type TransactionQuery } from '@example/db'
import { importedParents } from './exported-metadata.mts'

const numericParents = [
  { table: 'ledgers', retentionDays: 30, priority: -1, boost: +5 },
  { table: 'ledger_chunks', retentionDays: 60, priority: 0, boost: 1 },
] as const

const booleanParents = [
  { table: 'ledgers', active: true },
  { table: 'ledger_chunks', active: false },
] as const

const nullAndMixedParents = [
  { table: 'ledgers', archivedAt: null, note: 'primary' },
  { table: 'ledger_chunks', archivedAt: null, note: null },
] as const

export const sameFileExportedParents = [
  { table: 'ledgers', retentionDays: 30, active: true, archivedAt: null },
  { table: 'ledger_chunks', retentionDays: 60, active: false, archivedAt: null },
] as const

const filteredNullParents = nullAndMixedParents.filter(
  p => p.archivedAt === null && p.note !== null,
)

export async function lockNumeric(table: string) {
  const parent = numericParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE NOWAIT`)
}

export async function lockBoolean(table: string) {
  const parent = booleanParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function lockNullAndMixed(table: string) {
  const parent = nullAndMixedParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function lockTypedMetadataQuery(
  tx: TransactionQuery,
  table: (typeof numericParents)[number]['table'],
) {
  await tx(`LOCK TABLE ${table} IN ACCESS EXCLUSIVE MODE`)
}

export async function lockSameFileExported(table: string) {
  const parent = sameFileExportedParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function lockImportedMetadata(table: string) {
  const parent = importedParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function lockDerivedNullFilter(table: string) {
  const parent = filteredNullParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}
