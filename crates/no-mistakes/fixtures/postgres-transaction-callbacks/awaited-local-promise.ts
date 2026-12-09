import { transaction } from '@example/db';

export async function run() {
  await transaction(async (execute) => {
    await execute('SELECT id FROM items WHERE id = 1 FOR UPDATE');
    const write = execute('UPDATE items SET qty = 1 WHERE id = 1');
    await write;
  });
}

export async function conditional() {
  await transaction(async (execute) => {
    const write = execute('UPDATE items SET qty = 2 WHERE id = 1');
    if (write) {
      await write;
    }
  });
}
