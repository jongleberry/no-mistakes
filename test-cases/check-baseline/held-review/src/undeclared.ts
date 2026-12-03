import type { Executor, PoolClient } from '@example/db';

export function run(declared: Executor, missing: PoolClient) {
  declared.query('SELECT 1');
  missing.query('SELECT 2');
}
