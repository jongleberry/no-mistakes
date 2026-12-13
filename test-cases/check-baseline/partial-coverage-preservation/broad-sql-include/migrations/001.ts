import { query } from '@example/db';

export async function run() {
  return query('SELECT id FROM items');
}
