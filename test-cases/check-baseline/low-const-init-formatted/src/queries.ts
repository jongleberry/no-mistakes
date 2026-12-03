import { execute } from '@example/db';

declare function suffix(): string;

const QUERY = 'SELECT id FROM orders WHERE ' + suffix();
const ALIAS = QUERY;

export function listOrders() {
  return execute(
    ALIAS,
  );
}
