import { query, transaction } from '@example/db';

async function shadowedScalar(options: unknown) {
  const query = 0;
  await query('SELECT id FROM shadowed_scalar FOR UPDATE', options);
}

export async function run() {
  await transaction(async (execute) => {
    await shadowedScalar({ transaction: execute });
    await execute('SELECT id FROM shadowed_scalar_control');
  });
}
