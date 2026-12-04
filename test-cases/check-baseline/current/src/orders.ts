import { execute } from '@example/db';

declare const tail: string;
declare const client: { query(sql: string): void };

// Formatting and nearby edits preserve this entry.
execute(
  `/* list-orders */ SELECT  id
      FROM orders ${ tail }`,
);
execute(`/* list-returns */ SELECT id FROM archived_returns ${tail}`);
execute('/* list-shipments */ SELECT id FROM shipments LIMIT 5');
client
  .query('SELECT  id FROM orders');
client.query('SELECT id FROM orders');
client.query('SELECT id FROM returns');
// no-mistakes-unanalyzable: Catalog import supplies an offline query fixture.
execute(tail);
client.query('SELECT id FROM shipments'); // no-mistakes-unanalyzable: This is a search client.

// no-mistakes-unanalyzable:
execute(loadDynamicQuery());
const rowQuery = '/* list-refunds */ SELECT id FROM refunds LIMIT 20';
execute(rowQuery);
