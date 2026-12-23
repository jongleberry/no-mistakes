import type { TransactionQuery } from '@app/db'
import { buildSql } from '@app/builder'

export async function touchOutside(id: string, query: TransactionQuery) {
  await query('UPDATE jobs SET touched = true WHERE id = $1', [id])
}

export async function lockOutside(id: string, query: TransactionQuery) {
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
}

export async function lockOutsideUntyped(id, query) {
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
}

export async function buildOutside(input: string, query: TransactionQuery) {
  await query(buildSql(input))
}

export async function truncatedOutside(
  [a, b, c, d, e]: boolean[],
  query: TransactionQuery,
) {
  await query(
    `SELECT ${a ? 'a' : 'b'}, ${b ? 'c' : 'd'}, ${c ? 'e' : 'f'}, ${d ? 'g' : 'h'}, ${e ? 'i' : 'j'} FROM jobs`,
  )
}
