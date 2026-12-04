import { execute } from '@example/db';

execute(
  `SELECT ordered_at FROM orders
    WHERE ordered_at IS NULL OR ordered_at = $1
    LIMIT 5`,
);

execute(`SELECT ordered_at FROM orders WHERE ordered_at IS NULL OR ordered_at = $1
  LIMIT 20`);
