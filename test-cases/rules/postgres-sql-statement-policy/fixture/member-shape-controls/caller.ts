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
import { helper, makeBegin, type Pool } from '@example/db'
const begin = makeBegin()
const ready = await begin()
ready.client.query('TRUNCATE aliased')
const pending = begin()
pending.client.query('TRUNCATE pending')
declare const prefix: [number, (x: Client) => void]
helper(...prefix, q => q.query('TRUNCATE spread'))
async function generic<Pool extends { connect(): Promise<any> }>(shadow: Pool) {
  (await shadow.connect()).query('TRUNCATE shadow')
}
async function invalidated(changed: Pool, replacement: any) {
  changed = replacement
  ;(await changed.connect()).query('TRUNCATE replaced')
}
async function stable(original: Pool) {
  (await original.connect()).query('TRUNCATE stable')
}
import type { Storage } from '@alias/db'
function alias(db: Storage) { db.query('TRUNCATE public_alias') }
