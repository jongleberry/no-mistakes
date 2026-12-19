import type { QueryExecutor } from '@workspace/source'
export function source(x: QueryExecutor) { x.query('TRUNCATE source_executor') }
