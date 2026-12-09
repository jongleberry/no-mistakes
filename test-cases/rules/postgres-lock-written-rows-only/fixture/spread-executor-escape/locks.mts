import { runWithTransaction } from '@example/db';

declare function opaque(...inputs: unknown[]): Promise<void>;

export async function spreadEscape() {
  await runWithTransaction(async (q) => {
    await q('SELECT id FROM items WHERE id = 1 FOR UPDATE');
    await opaque(...[q]);
    await q('UPDATE items SET qty = 1 WHERE id = 1');
  });
}
