import type { QueryExecutor, TransactionQuery } from '@db/core'

export const read: QueryExecutor = async () => ({})
export const write: QueryExecutor = async () => ({})
export const beginTransaction = async (): Promise<TransactionQuery> =>
  Object.assign(
    async () => ({}),
    {
      commit: async () => {},
    },
  )

export type { OpaqueOptions, QueryExecutor, QueryOptions, TransactionQuery } from '@db/core'
