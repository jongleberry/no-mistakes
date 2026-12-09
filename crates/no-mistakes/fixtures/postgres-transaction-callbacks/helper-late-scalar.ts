import { transaction } from '@example/db';

async function getStatus(_execute: unknown) {
  return status;
  const status = true;
}

async function updateUser(execute: unknown) {
  await getStatus(execute);
  await execute('UPDATE users SET qty = 1 WHERE id = 7');
}

export async function run() {
  await transaction(async (execute) => {
    await execute('SELECT id FROM users WHERE id = 7 FOR UPDATE');
    await updateUser(execute);
  });
}
