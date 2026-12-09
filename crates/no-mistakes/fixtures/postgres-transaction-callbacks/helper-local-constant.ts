import { transaction } from '@example/db';

function sqlFreeLocalConstant(_execute: unknown) {
  const result = true;
  return result;
}

export async function run() {
  await transaction(async (execute) => {
    await sqlFreeLocalConstant(execute);
    await execute('SELECT id FROM local_constant_helpers');
  });
}
