import { execute } from '@example/db';
import { statement } from './origin.js';
execute(statement()); execute('SELECT 1'); // no-mistakes-disable-line postgres-sql-shape-policy
