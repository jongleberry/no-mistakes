import { execute } from '@example/db';

execute('SELECT id FROM orders OFFSET 3');
