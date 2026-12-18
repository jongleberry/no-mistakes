import { openTransaction } from '../transaction'
import type { TxExecutor } from '@example/db'
interface SearchClient { query(text: string): Promise<unknown> }
export function run() {
  return openTransaction(async (tx: TxExecutor | SearchClient) => {
    await tx.query('SELECT id FROM items WHERE id = 1 FOR UPDATE')
    await tx.query('UPDATE items SET active = true WHERE id = 1')
  })
}
