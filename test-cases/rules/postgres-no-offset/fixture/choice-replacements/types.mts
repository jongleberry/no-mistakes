import type { QueryExecutor } from '@db/psql'

export type Options = { nested: { first?: QueryExecutor; last: QueryExecutor } }
export type Hidden = any
