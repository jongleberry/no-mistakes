import { query as direct, type TransactionQuery } from '@db/psql'
import type { Opaque } from './opaque'

export function intersection(options: { query?: TransactionQuery } & Opaque) {
  const run = options?.query ?? direct
  run('SELECT id FROM uncertain OFFSET 1')
}
