import { beginTransaction } from './db.mts'
export async function direct() {
  await using transaction = await beginTransaction()
  await using second = await beginTransaction()
  await second('SELECT 1')
  await transaction.commit()
}
