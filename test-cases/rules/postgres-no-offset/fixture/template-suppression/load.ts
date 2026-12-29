import { query } from "db";
query(`
SELECT id FROM orders
OFFSET 1 -- no-mistakes-disable-line postgres-no-offset
`);
query(`
SELECT id FROM orders
-- no-mistakes-disable-next-line postgres-no-offset
OFFSET 2
`);
query(`
SELECT id FROM orders
OFFSET 3 -- no-mistakes-disable-line postgres-explicit-columns
`);
