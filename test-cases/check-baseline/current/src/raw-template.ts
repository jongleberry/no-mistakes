import { execute } from '@example/db';

execute(buildQuery(String.raw`SELECT id FROM orders WHERE label = '
'`));
execute(String.raw`/* list-orders */ SELECT id FROM orders`);
execute("/* unfinished-query */ SELECT id FROM 'unfinished ");
