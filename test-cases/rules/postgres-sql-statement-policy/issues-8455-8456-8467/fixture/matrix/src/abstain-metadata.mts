import { query, type TransactionQuery } from '@example/db'
import {
  nestedObjectExportedParents,
  nonConstExportedParents,
  runtimeExportedParents,
} from './exported-metadata.mts'

declare function expose(value: unknown): void
declare function runtimeDays(): number

const nonStringMetaParents = [
  { table: 'ledgers', retentionDays: 30, active: true, archivedAt: null, note: 'a' },
  { table: 'ledger_chunks', retentionDays: 60, active: false, archivedAt: null, note: null },
] as const

const escapingRecordParents = [
  { table: 'ledgers', retentionDays: 30, active: true, archivedAt: null, note: 'a' },
  { table: 'ledger_chunks', retentionDays: 60, active: false, archivedAt: null, note: null },
] as const

const mutatedRecordParents = [
  { table: 'ledgers', retentionDays: 30, active: true, archivedAt: null, note: 'a' },
  { table: 'ledger_chunks', retentionDays: 60, active: false, archivedAt: null, note: null },
] as const

const unguardedFindParents = [
  { table: 'ledgers', retentionDays: 30, active: true, archivedAt: null, note: 'a' },
  { table: 'ledger_chunks', retentionDays: 60, active: false, archivedAt: null, note: null },
] as const

const overwrittenKeyParents = [
  { table: 'ledgers', table: null },
  { table: 'ledger_chunks', table: 42 },
] as const

const mutatedParents = [
  { table: 'ledgers', retentionDays: 30 },
  { table: 'ledger_chunks', retentionDays: 60 },
]
mutatedParents.push({ table: 'extra', retentionDays: 90 })

const escapingParents = [
  { table: 'ledgers', retentionDays: 30 },
  { table: 'ledger_chunks', retentionDays: 60 },
] as const
expose(escapingParents)

const runtimeFieldParents = [
  { table: 'ledgers', retentionDays: runtimeDays() },
  { table: 'ledger_chunks', retentionDays: 60 },
] as const

const nonConstLocal = [
  { table: 'ledgers', retentionDays: 30 },
  { table: 'ledger_chunks', retentionDays: 60 },
]

export const sameFileNonConstExport = [
  { table: 'ledgers', retentionDays: 30 },
  { table: 'ledger_chunks', retentionDays: 60 },
]

export async function abstainNonStringFieldRead(table: string) {
  const parent = nonStringMetaParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.retentionDays} IN ACCESS EXCLUSIVE MODE`)
  await query(`LOCK TABLE ${parent.active} IN ACCESS EXCLUSIVE MODE`)
  await query(`LOCK TABLE ${parent.archivedAt} IN ACCESS EXCLUSIVE MODE`)
  await query(`LOCK TABLE ${parent.note} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainOverwrittenKey(table: string) {
  const parent = overwrittenKeyParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainMutatedArray(table: string) {
  const parent = mutatedParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainEscapingArray(table: string) {
  const parent = escapingParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainEscapingFoundRecord(table: string) {
  const parent = escapingRecordParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  expose(parent)
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainMutatedFoundRecord(table: string) {
  const parent = mutatedRecordParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  ;(parent as { table: string }).table = 'other'
  await query(`LOCK TABLE ${parent.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainNonConstExports(table: string) {
  const localExp = sameFileNonConstExport.find(p => p.table === table)
  if (!localExp) throw new Error('missing')
  await query(`LOCK TABLE ${localExp.table} IN ACCESS EXCLUSIVE MODE`)

  const importedExp = nonConstExportedParents.find(p => p.table === table)
  if (!importedExp) throw new Error('missing')
  await query(`LOCK TABLE ${importedExp.table} IN ACCESS EXCLUSIVE MODE`)

  const nestedExp = nestedObjectExportedParents.find(p => p.table === table)
  if (!nestedExp) throw new Error('missing')
  await query(`LOCK TABLE ${nestedExp.table} IN ACCESS EXCLUSIVE MODE`)

  const runtimeExp = runtimeExportedParents.find(p => p.table === table)
  if (!runtimeExp) throw new Error('missing')
  await query(`LOCK TABLE ${runtimeExp.table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainRuntimeFieldRead(table: string) {
  const parent = runtimeFieldParents.find(p => p.table === table)
  if (!parent) throw new Error('missing')
  await query(`LOCK TABLE ${parent.retentionDays} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainWidenedTypeof(
  tx: TransactionQuery,
  table: (typeof nonConstLocal)[number]['table'],
) {
  await tx(`LOCK TABLE ${table} IN ACCESS EXCLUSIVE MODE`)
}

export async function abstainUnguardedFind(table: string) {
  const parent = unguardedFindParents.find(p => p.table === table)
  await query(`LOCK TABLE ${parent?.table} IN ACCESS EXCLUSIVE MODE`)
}
