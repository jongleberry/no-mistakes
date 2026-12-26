import type { Executor } from '@example/db';

export function loadAccountClean(declared: Executor) {
  declared.query('SELECT id FROM jobs');
}
