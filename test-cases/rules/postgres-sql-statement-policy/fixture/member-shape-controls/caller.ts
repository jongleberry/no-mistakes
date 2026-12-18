import { mixed } from '@example/db'
import type { Client, QueryExecutor } from '@example/db'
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
