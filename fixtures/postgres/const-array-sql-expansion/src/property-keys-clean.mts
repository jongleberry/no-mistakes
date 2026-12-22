import type { TxQuery } from '@db/client'

const specs = [
  { table: 'ledgers', digest: 'body_digest', filter: 'id = $1' },
  { table: 'catalogs', digest: 'file_digest', filter: 'id = $1' },
] as const

export function plainPropertyKey(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [item.recordId])
}

export function reversedPropertyKey(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => item.kind === entry.table)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [item.recordId])
}

export function nestedPropertyKey(
  query: TxQuery,
  req: { payload: { kind: 'ledgers' | 'catalogs' }; recordId: string },
) {
  const spec = specs.find(entry => entry.table === req.payload.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [req.recordId])
}

export function optionalPropertyKey(
  query: TxQuery,
  item: { kind?: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [item.recordId])
}

export function optionalChainPropertyKey(
  query: TxQuery,
  req?: { payload?: { kind: 'ledgers' | 'catalogs' }; recordId: string },
) {
  const spec = specs.find(entry => entry.table === req?.payload?.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [req?.recordId])
}

export function unionObjectKey(
  query: TxQuery,
  item:
    | { variant: 'a'; kind: 'ledgers'; recordId: string }
    | { variant: 'b'; kind: 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [item.recordId])
}

export function destructuredParamKey(
  query: TxQuery,
  { kind, recordId }: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = specs.find(entry => entry.table === kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [recordId])
}

export function nestedDestructuredParamKey(
  query: TxQuery,
  { payload: { kind }, recordId }: { payload: { kind: 'ledgers' | 'catalogs' }; recordId: string },
) {
  const spec = specs.find(entry => entry.table === kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT ${spec.digest} FROM ${spec.table} WHERE ${spec.filter}`, [recordId])
}
