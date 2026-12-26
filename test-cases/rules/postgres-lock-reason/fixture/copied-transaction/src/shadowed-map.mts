import { beginTransaction, type TransactionQuery } from '@app/db'

type Map = { get(tx: TransactionQuery): void }

function readWithShadowedMap(store: Map, tx: TransactionQuery) {
  store.get(tx)
}

export async function shadowedMapTwin(store: Map) {
  await using query = await beginTransaction()
  readWithShadowedMap(store, query)
}
