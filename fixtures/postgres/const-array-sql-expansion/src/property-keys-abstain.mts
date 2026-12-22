import type { TxQuery } from '@db/client'

declare function resolveKind(item: unknown): string

const specs = [
  { table: 'ledgers', digest: 'body_digest', filter: 'id = $1' },
  { table: 'catalogs', digest: 'file_digest', filter: 'id = $1' },
] as const

const mutatedSpecs = [
  { table: 'ledgers', digest: 'body_digest', filter: 'id = $1' },
  { table: 'catalogs', digest: 'file_digest', filter: 'id = $1' },
]
mutatedSpecs.push({ table: 'extra', digest: 'd', filter: 'id = $1' })

export function unguardedPropertyKey(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === item.kind)
  return query(`SELECT ${spec?.digest} FROM ${spec?.table}`, [item.recordId])
}

export function nonExitingGuard(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === item.kind)
  if (!spec) console.warn('missing')
  return query(`SELECT ${spec!.digest} FROM ${spec!.table}`, [item.recordId])
}

export function reassignedResult(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
  fallback: { table: string; digest: string; filter: string },
) {
  let spec = specs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  spec = fallback
  return query(`SELECT ${spec.digest} FROM ${spec.table}`, [item.recordId])
}

export function mutatedArray(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = mutatedSpecs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table}`, [item.recordId])
}

export function computedPropertyKey(
  query: TxQuery,
  item: Record<string, string>,
  field: string,
) {
  const spec = specs.find(entry => entry.table === item[field])
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table}`, [])
}

export function callExpressionKey(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs' },
) {
  const spec = specs.find(entry => entry.table === resolveKind(item))
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table}`, [])
}

export function mutatedKeyInterpolatedInSql(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  item.kind = 'ledgers'
  return query(`SELECT ${spec.digest} FROM ${item.kind}`, [item.recordId])
}

export function unguardedDestructuredKey(
  query: TxQuery,
  { kind, recordId }: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === kind)
  return query(`SELECT ${spec?.digest} FROM ${spec?.table}`, [recordId])
}
