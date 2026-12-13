import { execute } from '@example/db';

export function listAllOrders() {
  return execute('SELECT * FROM orders');
}
