import { runWithTransaction } from '@example/db';

declare function opaque(...inputs: unknown[]): Promise<void>;

export async function unresolvedInputs() {
  await runWithTransaction(async (q) => {
    await opaque(...[q]);
    await q('SELECT id FROM items WHERE id = 1 FOR UPDATE');
    await q('UPDATE items SET qty = 1 WHERE id = 1');
    await q('SELECT id FROM items WHERE id = 2 FOR UPDATE');
    await q('UPDATE items SET qty = 2 WHERE id = 2');
    await q('SELECT id FROM items WHERE id = 3 FOR UPDATE');
    await q('UPDATE items SET qty = 3 WHERE id = 3');
    await q('SELECT id FROM items WHERE id = 4 FOR UPDATE');
    await q('UPDATE items SET qty = 4 WHERE id = 4');
    await q('SELECT id FROM items WHERE id = 5 FOR UPDATE');
    await q('UPDATE items SET qty = 5 WHERE id = 5');
    await q('SELECT id FROM items WHERE id = 6 FOR UPDATE');
    await q('UPDATE items SET qty = 6 WHERE id = 6');
    await q('SELECT id FROM items WHERE id = 7 FOR UPDATE');
    await q('UPDATE items SET qty = 7 WHERE id = 7');
    await q('SELECT id FROM items WHERE id = 8 FOR UPDATE');
    await q('UPDATE items SET qty = 8 WHERE id = 8');
    await q('SELECT id FROM items WHERE id = 9 FOR UPDATE');
    await q('UPDATE items SET qty = 9 WHERE id = 9');
    await q('SELECT id FROM items WHERE id = 10 FOR UPDATE');
    await q('UPDATE items SET qty = 10 WHERE id = 10');
    await q('SELECT id FROM items WHERE id = 11 FOR UPDATE');
    await q('UPDATE items SET qty = 11 WHERE id = 11');
    await q('SELECT id FROM items WHERE id = 12 FOR UPDATE');
    await q('UPDATE items SET qty = 12 WHERE id = 12');
  });
}
