import type { QueryExecutor as Run } from '@db/psql'

export function log(run: Readonly<Run>) {
  return run('SELECT id FROM local_shadow FOR UPDATE')
}
type Readonly<T> = any
