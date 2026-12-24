import { sql } from '@example/db';
import { execute } from '@example/executor';

export async function run() {
  return execute(sql`SELECT id FROM items WHERE id = 1`);
}
