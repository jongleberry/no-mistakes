import type { OwnedTransaction } from './setup.mjs'
export async function owned(query: OwnedTransaction) { await query.client.query('TRUNCATE owned_table') }
