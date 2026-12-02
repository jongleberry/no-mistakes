import { execute } from '@example/db';

const text = `SELECT id FROM shipments
OFFSET 1`;
execute(text);

const label = ' postgres-no-offset: this string is not a reason'; execute('SELECT id FROM orders OFFSET 2'); // no-mistakes-disable-line postgres-no-offset
execute('SELECT id FROM orders OFFSET 3'); // no-mistakes-disable-line postgres-no-offset: bulk lookup accepts the cost
// no-mistakes-disable-next-line postgres-no-offset: the report uses page numbers
execute('SELECT id FROM orders OFFSET 4');
