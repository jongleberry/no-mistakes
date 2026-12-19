import type { QueryExecutor } from '@workspace/other'
export function barrel(foreign: QueryExecutor) { foreign.query('TRUNCATE barrel_foreign_type') }
import type { Real, Pool as Fake } from '@workspace/other'
export function real(client: Real) { client.query('TRUNCATE renamed_real') }
export function fake(logger: Fake) { logger.query('TRUNCATE renamed_fake') }
import type { QueryExecutor as Foreign } from '@workspace/other/reexport'
export function imported(x: Foreign) { x.query('TRUNCATE imported_foreign') }
