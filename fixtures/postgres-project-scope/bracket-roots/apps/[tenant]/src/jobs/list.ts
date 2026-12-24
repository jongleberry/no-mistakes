import { query } from '@example/db';

export const list = (page: number) =>
  query('SELECT id FROM users ORDER BY id LIMIT 20 OFFSET $1', [page * 20]);
