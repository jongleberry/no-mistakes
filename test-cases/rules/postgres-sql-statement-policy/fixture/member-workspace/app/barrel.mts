import type { QueryExecutor } from '@workspace/other'
export function barrel(foreign: QueryExecutor) { foreign.query('TRUNCATE barrel_foreign_type') }
