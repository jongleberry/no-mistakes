// Each call is the only one of its transaction, and its callee is not read.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { save } from '@app/store'

export async function method(
  id: string,
  repo: { claim(id: string, query: TransactionQuery): Promise<void> },
) {
  await using query = await beginTransaction()
  await repo.claim(id, query)
}

export async function adapter(adapter: {
  lock(query: TransactionQuery): Promise<void>
}) {
  await using query = await beginTransaction()
  await adapter.lock(query)
}

export async function options() {
  await using query = await beginTransaction()
  await save({ query })
}
