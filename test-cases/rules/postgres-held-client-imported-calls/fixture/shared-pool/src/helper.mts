import { beginBoundedTransaction } from './db.mts'

export async function imported() {
  await using inner = await beginBoundedTransaction()
  await inner.commit()
}
