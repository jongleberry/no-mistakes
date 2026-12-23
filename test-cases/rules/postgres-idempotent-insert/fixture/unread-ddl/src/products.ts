import { query } from '@example/db';

export function saveProduct(id: string, title: string) {
  return query(
    'INSERT INTO products (id, title) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET title = EXCLUDED.title',
    [id, title],
  );
}
