import type { TxQuery } from '@db/client'
import { BANNED_OFFSET_CTE } from './fragments.mts'

const propertySpecs = [
  { table: 'ledgers', tail: 'ORDER BY id LIMIT 1' },
  { table: 'catalogs', tail: 'ORDER BY id LIMIT 1 OFFSET 1' },
] as const

export function recoverPropertyKeyBannedAlternative(
  query: TxQuery,
  item: { kind: 'ledgers' | 'catalogs'; recordId: string },
) {
  const spec = propertySpecs.find(entry => entry.table === item.kind)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT id FROM ${spec.table} WHERE id = $1 ${spec.tail}`, [item.recordId])
}

const bins = ['bins', 'shelves'] as const

const importedConstPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${BANNED_OFFSET_CTE}` : ')',
}))

export function recoverImportedConstBannedAlternative(query: TxQuery, name: string) {
  const plan = importedConstPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH kept AS (SELECT id FROM ${plan.table} WHERE id = $1${plan.cteTail} SELECT count(*) FROM kept`,
    ['1'],
  )
}

const tables64 = [
  't00', 't01', 't02', 't03', 't04', 't05', 't06', 't07',
  't08', 't09', 't10', 't11', 't12', 't13', 't14', 't15',
  't16', 't17', 't18', 't19', 't20', 't21', 't22', 't23',
  't24', 't25', 't26', 't27', 't28', 't29', 't30', 't31',
  't32', 't33', 't34', 't35', 't36', 't37', 't38', 't39',
  't40', 't41', 't42', 't43', 't44', 't45', 't46', 't47',
  't48', 't49', 't50', 't51', 't52', 't53', 't54', 't55',
  't56', 't57', 't58', 't59', 't60', 't61', 't62', 't63',
] as const

const plans64 = tables64.map(table => ({
  table,
  cteTail: table === 't63' ? `)${BANNED_OFFSET_CTE}` : ')',
}))

export function recover64thMemberBannedAlternative(query: TxQuery, name: string) {
  const plan = plans64.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH kept AS (SELECT id FROM ${plan.table} WHERE id = $1${plan.cteTail} SELECT count(*) FROM kept`,
    ['1'],
  )
}

const optionalClausePlans = bins.map(table => ({
  table,
  suffix: table === 'bins' ? ' OFFSET 1' : '',
}))

export function recoverOptionalClauseBannedAlternative(query: TxQuery, name: string) {
  const plan = optionalClausePlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `SELECT id FROM ${plan.table} WHERE id = $1 ORDER BY id LIMIT 1${plan.suffix}`,
    ['1'],
  )
}

declare function dynamicTarget(name: string): string
const opaqueKeyPlans = bins.map(table => ({
  table,
  target: table === 'bins' ? dynamicTarget(table) : 'ledgers',
}))

export function recoverOpaqueKeyFieldDoesNotDropBannedAlternative(query: TxQuery, name: string) {
  const src = opaqueKeyPlans.find(entry => entry.table === name)
  if (!src) throw new Error('unknown src')
  const { target } = src
  const spec = propertySpecs.find(entry => entry.table === target)
  if (!spec) throw new Error('unknown spec')
  return query(`SELECT id FROM ${spec.table} WHERE id = $1 ${spec.tail}`, ['1'])
}
