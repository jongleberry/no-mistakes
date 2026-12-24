import type { TransactionQuery } from '@app/db'

const NAMES = ['id', 'label'] as const

// The executor has a type, so this file's statements are judged here.
export async function touchFiltered(mine: boolean, query: TransactionQuery) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  await query(`UPDATE jobs SET seen = true WHERE ${filters.join(' AND ')}`, [mine])
}

export async function claimFiltered(mine: boolean, query: TransactionQuery) {
  const filters: string[] = []
  if (mine) filters.push('owner_id = $1')
  const where = filters.length ? 'WHERE ' + filters.join(' AND ') : ''
  await query(`SELECT id FROM jobs ${where} FOR UPDATE`, [mine])
}

export async function claimMaybeEmpty(mine: boolean, query: TransactionQuery) {
  const filters: string[] = []
  if (mine) filters.push('owner_id = $1')
  await query(`UPDATE jobs SET seen = true WHERE ${filters.join(' AND ')}`, [mine])
}

export async function readColumns(query: TransactionQuery) {
  await query(`SELECT ${NAMES.join(', ')} FROM jobs`)
}

// Without a type, only the caller shows that `query` runs SQL.
export async function touchUntyped(mine: boolean, query) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  await query(`UPDATE jobs SET seen = true WHERE ${filters.join(' AND ')}`, [mine])
}

export async function claimUntyped(mine: boolean, query) {
  const filters = ['deleted_at IS NULL']
  if (mine) filters.push('owner_id = $1')
  await query(`SELECT id FROM jobs WHERE ${filters.join(' AND ')} FOR UPDATE`, [mine])
}

export async function maybeEmptyUntyped(mine: boolean, query) {
  const filters: string[] = []
  if (mine) filters.push('owner_id = $1')
  await query(`UPDATE jobs SET seen = true WHERE ${filters.join(' AND ')}`, [mine])
}
