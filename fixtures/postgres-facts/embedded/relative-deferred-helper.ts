import { openTransaction } from '../transaction';

export async function run() {
  await openTransaction(async (tx: { query(sql: string): Promise<unknown> }) => {
    const deferred = async () => {
      await tx.query('SELECT id FROM deferred_items FOR UPDATE');
    };
    return deferred;
  });
}
