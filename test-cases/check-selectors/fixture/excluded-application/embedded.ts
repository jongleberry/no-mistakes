import { query } from '@example/db';

query(`
-- no-mistakes-disable-next-line postgres-required-predicates: legacy query predates the policy
SELECT id FROM orders
`, []);
