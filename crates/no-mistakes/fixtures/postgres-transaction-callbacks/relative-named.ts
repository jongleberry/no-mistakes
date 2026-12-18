import { openTransaction } from '../transaction'
interface Handle { query(text: string): Promise<unknown> }
export async function run() {
  await openTransaction(async (tx: Handle) => {
    await tx.query('TRUNCATE named_callback')
  })
}
