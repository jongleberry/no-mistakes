import { mixed } from '@example/db'
import type { Client } from '@example/db'
interface Wrapper {
  (text: string): void
  query: QueryExecutor
}
function unrelated(input: { query: Wrapper }) {
  input.query('TRUNCATE unrelated')
}
mixed({ query(text: string) {} }, value => value.query('TRUNCATE ambiguous'))
interface Shared { client: Client }
declare function Shared(): void
function scoped(arg: Shared) { arg.client.query('TRUNCATE shared') }
import type { QueryExecutor } from '@example/db/sql'
import { withLogger, WithTransaction } from '@example/db'
withLogger(logger => logger.query('TRUNCATE log'))
WithTransaction(client => client.query('TRUNCATE audit'))
