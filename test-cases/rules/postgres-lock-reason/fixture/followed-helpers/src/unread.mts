import type { TransactionQuery } from '@app/db'
import { audit } from '@app/audit'
import { buildSql } from '@app/builder'

export async function buildInside(input: string, query: TransactionQuery) {
  await query(buildSql(input))
}

export async function handOff(id: string, query: TransactionQuery) {
  await audit(id, query)
}

export async function lockThroughAdapter(
  adapter: { lock(query: TransactionQuery): Promise<void> },
  query: TransactionQuery,
) {
  await adapter.lock(query)
}

const held: { query?: TransactionQuery } = {}

export async function remember(query: TransactionQuery) {
  held.query = query
}

export async function partlyRead(id: string, query: TransactionQuery) {
  await query('UPDATE jobs SET seen = true WHERE id = $1', [id])
  await audit(id, query)
}
