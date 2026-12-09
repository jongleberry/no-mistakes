import { query, sql, transaction } from '@example/db';

async function shadowedTag(options: unknown) {
  const sql = 0;
  await query(sql`SELECT id FROM shadowed_tag FOR UPDATE`, options);
}

export async function run() {
  await transaction(async (execute) => {
    await shadowedTag({ transaction: execute });
    await execute('SELECT id FROM shadowed_tag_control');
  });
}
