import { sql } from '@example/db';

sql`SELECT id FROM orders OFFSET 1`;
sql`SELECT id
  FROM orders
  OFFSET 1`;
sql`SELECT id FROM shipments OFFSET 1`;
