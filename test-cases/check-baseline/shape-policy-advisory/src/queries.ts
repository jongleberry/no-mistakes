import { execute } from '@example/db';

export function run(id: string) {
  return execute(
    'SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1 LIMIT 5',
    [id],
  );
}
