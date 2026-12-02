import { execute } from '@example/db';

declare const table: string;
declare const statement: string;

execute(statement);
execute(`/* load-orders */ SELECT id FROM ${table}`);
execute('/* list-orders */ SELECT id FROM orders LIMIT 20');

declare const enabled: boolean;
function renderOrders(recent: boolean) {
  if (recent) return '/* orders */ SELECT id FROM orders';
  return '/* orders */ SELECT (';
}
execute(renderOrders(enabled));
