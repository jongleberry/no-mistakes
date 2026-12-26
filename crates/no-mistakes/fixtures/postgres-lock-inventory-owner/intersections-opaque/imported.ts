import type { QueryExecutor as Run } from '@db/psql'
import type { Fake as Readonly } from './opaque-types'

export function log(run: Readonly<Run>) {
  return run('SELECT id FROM imported_shadow FOR UPDATE')
}
