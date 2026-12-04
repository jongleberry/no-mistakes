import { transaction } from '@example/db';

function lockFirst(execute, id, _ignored) {
  return execute('SELECT id FROM users WHERE id = $1 FOR UPDATE', [id]);
}

function lockLast(execute, _ignored, id) {
  return execute('SELECT user_id FROM users WHERE user_id = $1 FOR UPDATE', [id]);
}

export async function mutateAfterBind(id: number) {
  await transaction(async (execute) => {
    await execute('UPDATE users SET active = true WHERE id = $1', [id]);
    await lockFirst(execute, id, (id = 2));
  });
}

export async function mutateBeforeBind(id: number) {
  await transaction(async (execute) => {
    await execute('UPDATE users SET active = true WHERE user_id = $1', [id]);
    await lockLast(execute, (id = 2), id);
  });
}
