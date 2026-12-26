import type { Executor, PoolClient } from '@example/db';

export function loadAccount(declared: Executor, missing: PoolClient) {
  declared.query('SELECT id FROM jobs');
  missing.query('SELECT id FROM jobs');
}
