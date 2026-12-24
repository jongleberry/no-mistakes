import type { TransactionQuery } from '@app/db'

export async function claimJob(id: string, query: TransactionQuery) {
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
}

export async function claimReasoned(id: string, query: TransactionQuery) {
  // lock-reason: prevents: double claim; writer: job worker
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
}
