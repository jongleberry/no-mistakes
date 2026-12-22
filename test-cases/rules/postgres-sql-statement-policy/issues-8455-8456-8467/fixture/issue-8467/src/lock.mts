import type { TransactionQuery } from '@data-stores/psql'
const providers = ['facebook','github','x'] as const
type Provider = (typeof providers)[number]
export async function lock(query: TransactionQuery, provider: Provider, now: Date, accountId?: string) {
  const filter = accountId ? 'AND id = $2::uuid' : ''
  return query(`SELECT id FROM ${provider}_accounts WHERE updated_at < $1::timestamptz ${filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED`, accountId ? [now,accountId] : [now])
}
