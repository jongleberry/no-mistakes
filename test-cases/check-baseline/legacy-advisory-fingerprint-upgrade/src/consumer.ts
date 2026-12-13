import { execute } from '@example/db';
import { orderQuery } from './helper';

export function listOrders() {
  return execute(orderQuery());
}
