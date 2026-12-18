import type { TxExecutor } from '../transaction'
import { openTransaction } from '../transaction'
interface SearchClient { query(text: string): Promise<unknown> }
export function localFirst(c: SearchClient | TxExecutor) {
  c.query('TRUNCATE local_first')
}
export function importedFirst(c: TxExecutor | SearchClient) {
  c.query('TRUNCATE imported_first')
}
export function run() {
  return openTransaction(async (tx: SearchClient | TxExecutor) => {
    await tx.query('TRUNCATE factory_callback')
  })
}
