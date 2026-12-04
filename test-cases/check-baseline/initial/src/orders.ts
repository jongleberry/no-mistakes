import { execute } from '@example/db';

declare const tail: string;
declare const client: { query(sql: string): void };

execute(`/* list-orders */ SELECT id FROM orders ${tail}`);
execute(`/* list-returns */ SELECT id FROM returns ${tail}`);
execute(tail);
client.query('SELECT id FROM orders');
declare const rowQuery: string;
execute(rowQuery);
client.query('SELECT id FROM refunds');
