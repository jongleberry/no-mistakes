import type { QueryExecutor } from '@workspace/db'
export async function bounds(input: QueryExecutor) { await input.query<number>('TRUNCATE bounds_table') }
