import type { TransactionQuery } from '@app/db'

export const accountsByTransaction = new WeakMap<TransactionQuery, string>()

export const fakeStore = {
  get(tx: TransactionQuery) {
    return tx
  },
}
