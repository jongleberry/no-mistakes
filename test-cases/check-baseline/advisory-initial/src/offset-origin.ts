import { execute } from '@example/db';

const text = `SELECT id FROM orders
OFFSET 1`;
execute(text);
