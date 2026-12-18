import type { TransactionQuery } from '@db/psql'
import { probe } from './full'

export function call(table: string, id: string, options?: { query?: TransactionQuery }) {
  return probe(table, id, options?.query)
}
